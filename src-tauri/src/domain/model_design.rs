//! UA-ModelCompiler の入力形式（ModelDesign）と NodeSet の相互変換。
//! ModelDesign の XML の読み書きは `crate::xml::model_design` が受け持つ

use std::collections::{HashMap, HashSet};

use super::csv_nodes::own_namespace;
use super::definition::{definition_kind, update_definition, DefinitionKind};
use super::hierarchy::is_hierarchical_reference_type;
use super::instantiate::{add_mandatory_members, supertype, type_definition};
use super::method_arguments::{method_arguments, update_method_arguments, ArgumentDirection};
use super::model_compiler::parents;
use super::new_nodeset::new_nodeset;
use super::property::is_reference_type;
use super::references::ReferenceLibrary;
use super::standard_ids::{
    HAS_COMPONENT_ID, HAS_ENCODING_ID, HAS_MODELLING_RULE_ID, HAS_PROPERTY_ID, HAS_SUBTYPE_ID,
    HAS_TYPE_DEFINITION_ID, PROPERTY_TYPE_ID, UNION_ID,
};
use super::{
    Argument, DataTypeDefinition, DataTypeField, Identifier, LocalizedText, NodeBase, NodeId,
    NodeSet, QualifiedName, Reference, UADataType, UAMethod, UANode, UAObject, UAObjectType,
    UAReferenceType, UAVariable, UAVariableType,
};

/// OPC UA の標準の名前空間（ModelDesign で `ua:` の接頭辞を付ける）
pub const UA_NAMESPACE: &str = "http://opcfoundation.org/UA/";

const DATA_TYPE_ENCODING_TYPE_ID: u32 = 76;
const LOCALIZED_TEXT_ID: u32 = 21;
const ENUM_VALUE_TYPE_ID: u32 = 7594;

/// ModelDesign で名前を使う標準のノード（SymbolicName, ns=0 の数値 NodeId）
const STANDARD_NAMES: [(&str, u32); 95] = [
    ("Boolean", 1),
    ("SByte", 2),
    ("Byte", 3),
    ("Int16", 4),
    ("UInt16", 5),
    ("Int32", 6),
    ("UInt32", 7),
    ("Int64", 8),
    ("UInt64", 9),
    ("Float", 10),
    ("Double", 11),
    ("String", 12),
    ("DateTime", 13),
    ("Guid", 14),
    ("ByteString", 15),
    ("XmlElement", 16),
    ("NodeId", 17),
    ("ExpandedNodeId", 18),
    ("StatusCode", 19),
    ("QualifiedName", 20),
    ("LocalizedText", 21),
    ("Structure", 22),
    ("DataValue", 23),
    ("BaseDataType", 24),
    ("DiagnosticInfo", 25),
    ("Number", 26),
    ("Integer", 27),
    ("UInteger", 28),
    ("Enumeration", 29),
    ("Image", 30),
    ("References", 31),
    ("NonHierarchicalReferences", 32),
    ("HierarchicalReferences", 33),
    ("HasChild", 34),
    ("Organizes", 35),
    ("HasEventSource", 36),
    ("HasModellingRule", 37),
    ("HasEncoding", 38),
    ("HasDescription", 39),
    ("HasTypeDefinition", 40),
    ("GeneratesEvent", 41),
    ("Aggregates", 44),
    ("HasSubtype", 45),
    ("HasProperty", 46),
    ("HasComponent", 47),
    ("HasNotifier", 48),
    ("HasOrderedComponent", 49),
    ("BaseObjectType", 58),
    ("FolderType", 61),
    ("BaseVariableType", 62),
    ("BaseDataVariableType", 63),
    ("PropertyType", 68),
    ("DataTypeEncodingType", 76),
    ("ModellingRuleType", 77),
    ("ModellingRule_Mandatory", 78),
    ("ModellingRule_Optional", 80),
    ("ModellingRule_ExposesItsArray", 83),
    ("RootFolder", 84),
    ("ObjectsFolder", 85),
    ("TypesFolder", 86),
    ("ViewsFolder", 87),
    ("ObjectTypesFolder", 88),
    ("VariableTypesFolder", 89),
    ("DataTypesFolder", 90),
    ("ReferenceTypesFolder", 91),
    ("Duration", 290),
    ("UtcTime", 294),
    ("LocaleId", 295),
    ("Argument", 296),
    ("Range", 884),
    ("EUInformation", 887),
    ("BaseEventType", 2041),
    ("Server", 2253),
    ("DataItemType", 2365),
    ("AnalogItemType", 2368),
    ("DiscreteItemType", 2372),
    ("TwoStateDiscreteType", 2373),
    ("MultiStateDiscreteType", 2376),
    ("AlwaysGeneratesEvent", 3065),
    ("EnumValueType", 7594),
    ("HasCondition", 9006),
    ("ConditionType", 2782),
    ("AlarmConditionType", 2915),
    ("StateMachineType", 2299),
    ("FiniteStateMachineType", 2771),
    ("ModellingRule_OptionalPlaceholder", 11508),
    ("ModellingRule_MandatoryPlaceholder", 11510),
    ("OptionSet", 12755),
    ("Union", 12756),
    ("BaseAnalogType", 15318),
    ("AnalogUnitType", 17497),
    ("BaseInterfaceType", 17602),
    ("HasInterface", 17603),
    ("HasAddIn", 17604),
    ("MultiStateValueDiscreteType", 11238),
];

/// ModellingRule 属性の値（名前, ns=0 の数値 NodeId）
const MODELLING_RULES: [(&str, u32); 5] = [
    ("Mandatory", 78),
    ("Optional", 80),
    ("ExposesItsArray", 83),
    ("OptionalPlaceholder", 11508),
    ("MandatoryPlaceholder", 11510),
];

/// ValueRank 属性の値（名前, ValueRank）。Scalar（-1）は既定値
const VALUE_RANKS: [(&str, i32); 5] = [
    ("Scalar", -1),
    ("Array", 1),
    ("OneOrMoreDimensions", 0),
    ("ScalarOrArray", -2),
    ("ScalarOrOneDimension", -3),
];

/// AccessLevel 属性の値（名前, AccessLevel）。Read（1）は既定値
const ACCESS_LEVELS: [(&str, u8); 6] = [
    ("Read", 1),
    ("None", 0),
    ("Write", 2),
    ("ReadWrite", 3),
    ("HistoryRead", 5),
    ("HistoryReadWrite", 15),
];

/// 名前空間付きの名前（`ua:Double` など）
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DesignName {
    /// 名前空間 URI（分からなければ空）
    pub namespace: String,
    pub name: String,
}

impl DesignName {
    pub fn new(namespace: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            namespace: namespace.into(),
            name: name.into(),
        }
    }
}

/// ModelDesign のノードの要素
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignClass {
    ObjectType,
    VariableType,
    DataType,
    ReferenceType,
    Object,
    Variable,
    Property,
    Method,
}

impl DesignClass {
    pub const ALL: [DesignClass; 8] = [
        DesignClass::ObjectType,
        DesignClass::VariableType,
        DesignClass::DataType,
        DesignClass::ReferenceType,
        DesignClass::Object,
        DesignClass::Variable,
        DesignClass::Property,
        DesignClass::Method,
    ];

    pub fn element_name(self) -> &'static str {
        match self {
            DesignClass::ObjectType => "ObjectType",
            DesignClass::VariableType => "VariableType",
            DesignClass::DataType => "DataType",
            DesignClass::ReferenceType => "ReferenceType",
            DesignClass::Object => "Object",
            DesignClass::Variable => "Variable",
            DesignClass::Property => "Property",
            DesignClass::Method => "Method",
        }
    }

    pub fn from_element_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|class| class.element_name() == name)
    }

    fn is_instance(self) -> bool {
        matches!(
            self,
            DesignClass::Object
                | DesignClass::Variable
                | DesignClass::Property
                | DesignClass::Method
        )
    }

    /// 親からの参照の既定の型
    fn default_reference_type(self) -> u32 {
        match self {
            DesignClass::Property => HAS_PROPERTY_ID,
            _ => HAS_COMPONENT_ID,
        }
    }
}

/// DataType のフィールド、または Method の引数
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignField {
    pub name: String,
    pub data_type: Option<DesignName>,
    pub value_rank: Option<String>,
    /// 列挙値
    pub identifier: Option<i32>,
    pub is_optional: bool,
    pub description: Option<String>,
}

impl DesignField {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            data_type: None,
            value_rank: None,
            identifier: None,
            is_optional: false,
            description: None,
        }
    }
}

/// `References` 要素の参照
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignReference {
    pub reference_type: DesignName,
    pub target: DesignName,
    pub is_inverse: bool,
}

/// ModelDesign のノード。子（`Children`）は親の SymbolicName と `_` でつないだ名前で参照される
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignNode {
    pub class: DesignClass,
    /// 名前空間はモデルの名前空間
    pub symbolic_name: String,
    /// SymbolicName と違うときの BrowseName
    pub browse_name: Option<String>,
    /// BrowseName と違うときの DisplayName
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub numeric_id: Option<u32>,
    pub is_abstract: bool,
    pub base_type: Option<DesignName>,
    pub type_definition: Option<DesignName>,
    pub modelling_rule: Option<String>,
    /// 親からの参照の型（既定と違うときだけ）
    pub reference_type: Option<DesignName>,
    pub data_type: Option<DesignName>,
    pub value_rank: Option<String>,
    pub array_dimensions: Option<String>,
    pub access_level: Option<String>,
    pub historizing: bool,
    pub symmetric: bool,
    pub inverse_name: Option<String>,
    pub is_option_set: bool,
    pub fields: Vec<DesignField>,
    pub input_arguments: Vec<DesignField>,
    pub output_arguments: Vec<DesignField>,
    pub references: Vec<DesignReference>,
    pub children: Vec<DesignNode>,
}

impl DesignNode {
    pub fn new(class: DesignClass, symbolic_name: impl Into<String>) -> Self {
        Self {
            class,
            symbolic_name: symbolic_name.into(),
            browse_name: None,
            display_name: None,
            description: None,
            numeric_id: None,
            is_abstract: false,
            base_type: None,
            type_definition: None,
            modelling_rule: None,
            reference_type: None,
            data_type: None,
            value_rank: None,
            array_dimensions: None,
            access_level: None,
            historizing: false,
            symmetric: false,
            inverse_name: None,
            is_option_set: false,
            fields: Vec::new(),
            input_arguments: Vec::new(),
            output_arguments: Vec::new(),
            references: Vec::new(),
            children: Vec::new(),
        }
    }
}

/// ModelDesign の文書
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDesign {
    pub target_namespace: String,
    pub target_version: Option<String>,
    pub target_publication_date: Option<String>,
    /// モデルの名前空間と OPC UA の名前空間以外に使う名前空間 URI
    pub namespaces: Vec<String>,
    pub nodes: Vec<DesignNode>,
}

pub fn value_rank_name(value_rank: i32) -> Option<String> {
    let name = VALUE_RANKS
        .iter()
        .find(|(_, rank)| *rank == value_rank)
        .map_or("Array", |(name, _)| name);
    (value_rank != -1).then(|| name.to_string())
}

/// ValueRank 属性と ArrayDimensions 属性から ValueRank（2 次元以上は ArrayDimensions の数）
pub fn value_rank_of(name: Option<&str>, array_dimensions: Option<&str>) -> i32 {
    let rank = name
        .and_then(|name| VALUE_RANKS.iter().find(|(n, _)| *n == name))
        .map_or(-1, |(_, rank)| *rank);
    let dimensions = array_dimensions.map_or(0, |dims| dims.split(',').count());
    if rank == 1 && dimensions > 1 {
        i32::try_from(dimensions).unwrap_or(1)
    } else {
        rank
    }
}

pub fn access_level_name(access_level: u8) -> Option<String> {
    let name = ACCESS_LEVELS
        .iter()
        .find(|(_, level)| *level == access_level)
        .map_or("ReadWrite", |(name, _)| name);
    (access_level != 1).then(|| name.to_string())
}

pub fn access_level_of(name: Option<&str>) -> u8 {
    name.and_then(|name| ACCESS_LEVELS.iter().find(|(n, _)| *n == name))
        .map_or(1, |(_, level)| *level)
}

/// NodeSet を ModelDesign にする。NodeSet 自身の名前空間のノードを、階層参照の親の下に入れ子にして書く。
/// Method の引数・列挙型の EnumStrings・DataType の Encoding は、読み込むときに作り直すので書かない
pub fn to_model_design(set: &NodeSet) -> ModelDesign {
    let writer = DesignWriter::new(set);
    let nodes = writer
        .top_level
        .iter()
        .filter_map(|index| writer.node(*index, None))
        .collect();
    let model = set
        .models
        .iter()
        .find(|model| model.model_uri == writer.target);
    ModelDesign {
        target_namespace: writer.target.clone(),
        target_version: model.and_then(|m| m.version.clone()),
        target_publication_date: model.and_then(|m| m.publication_date.clone()),
        namespaces: set
            .namespace_uris
            .iter()
            .filter(|uri| **uri != writer.target)
            .cloned()
            .collect(),
        nodes,
    }
}

struct DesignWriter<'a> {
    set: &'a NodeSet,
    target: String,
    index_of: HashMap<&'a NodeId, usize>,
    /// 書くノードの、入れ子にする親
    parent_of: HashMap<usize, usize>,
    children_of: HashMap<usize, Vec<usize>>,
    top_level: Vec<usize>,
    /// 書かないノード（引数・EnumStrings などのプロパティ、Encoding）
    skipped: HashSet<usize>,
}

impl<'a> DesignWriter<'a> {
    fn new(set: &'a NodeSet) -> Self {
        let namespace = own_namespace(set);
        let target = usize::from(namespace)
            .checked_sub(1)
            .and_then(|index| set.namespace_uris.get(index))
            .cloned()
            .unwrap_or_default();
        let index_of: HashMap<&NodeId, usize> = set
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.node_id(), index))
            .collect();
        let hierarchy = parents(set);
        let skipped: HashSet<usize> = set
            .nodes
            .iter()
            .enumerate()
            .filter(|(index, node)| {
                let parent = hierarchy.get(index).map(|p| &set.nodes[*p]);
                let name = node.base().browse_name.name.as_str();
                let generated_property = match parent {
                    Some(UANode::Method(_)) => {
                        ["InputArguments", "OutputArguments"].contains(&name)
                    }
                    Some(UANode::DataType(_)) => ["EnumStrings", "EnumValues"].contains(&name),
                    _ => false,
                };
                generated_property
                    || type_definition(set, node)
                        == Some(NodeId::numeric(0, DATA_TYPE_ENCODING_TYPE_ID))
            })
            .map(|(index, _)| index)
            .collect();
        let written: Vec<usize> = (0..set.nodes.len())
            .filter(|index| {
                set.nodes[*index].node_id().namespace_index == namespace && !skipped.contains(index)
            })
            .collect();
        let mut parent_of = HashMap::new();
        let mut children_of: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut top_level = Vec::new();
        for &index in &written {
            match hierarchy.get(&index) {
                Some(&parent) if written.contains(&parent) => {
                    parent_of.insert(index, parent);
                    children_of.entry(parent).or_default().push(index);
                }
                _ => top_level.push(index),
            }
        }
        Self {
            set,
            target,
            index_of,
            parent_of,
            children_of,
            top_level,
            skipped,
        }
    }

    /// NodeId を ModelDesign の名前にする
    fn name_of(&self, node_id: &NodeId) -> DesignName {
        if let Some(&index) = self.index_of.get(node_id) {
            if node_id.namespace_index != 0 && self.is_written(index) {
                return DesignName::new(self.target.clone(), self.symbolic_id(index));
            }
        }
        if let NodeId {
            namespace_index: 0,
            identifier: Identifier::Numeric(number),
        } = node_id
        {
            let name = STANDARD_NAMES
                .iter()
                .find(|(_, id)| id == number)
                .map_or_else(|| node_id.to_string(), |(name, _)| (*name).to_string());
            return DesignName::new(UA_NAMESPACE, name);
        }
        DesignName::new("", node_id.to_string())
    }

    /// Alias 名・NodeId・組み込み型の名前を ModelDesign の名前にする
    fn name_of_text(&self, raw: &str) -> Option<DesignName> {
        match self.set.resolve_node_id(raw) {
            Ok(id) => Some(self.name_of(&id)),
            Err(_) => STANDARD_NAMES
                .iter()
                .find(|(name, _)| *name == raw.trim())
                .map(|(name, _)| DesignName::new(UA_NAMESPACE, *name)),
        }
    }

    fn is_written(&self, index: usize) -> bool {
        self.parent_of.contains_key(&index) || self.top_level.contains(&index)
    }

    /// 入れ子の親の SymbolicName と `_` でつないだ名前
    /// （親が循環していれば、一巡したところで止める）
    fn symbolic_id(&self, index: usize) -> String {
        let mut chain = vec![index];
        while let Some(&parent) = self.parent_of.get(chain.last().unwrap()) {
            if chain.contains(&parent) {
                break;
            }
            chain.push(parent);
        }
        chain
            .iter()
            .rev()
            .map(|&i| symbolic_name(&self.set.nodes[i].base().browse_name.name))
            .collect::<Vec<_>>()
            .join("_")
    }

    fn node(&self, index: usize, parent: Option<usize>) -> Option<DesignNode> {
        let set = self.set;
        let node = &set.nodes[index];
        let base = node.base();
        let type_definition = type_definition(set, node);
        let class = match node {
            UANode::ObjectType(_) => DesignClass::ObjectType,
            UANode::VariableType(_) => DesignClass::VariableType,
            UANode::DataType(_) => DesignClass::DataType,
            UANode::ReferenceType(_) => DesignClass::ReferenceType,
            UANode::Object(_) => DesignClass::Object,
            UANode::Variable(_)
                if type_definition == Some(NodeId::numeric(0, PROPERTY_TYPE_ID)) =>
            {
                DesignClass::Property
            }
            UANode::Variable(_) => DesignClass::Variable,
            UANode::Method(_) => DesignClass::Method,
        };
        let mut design = DesignNode::new(class, symbolic_name(&base.browse_name.name));
        if base.browse_name.name != design.symbolic_name {
            design.browse_name = Some(base.browse_name.name.clone());
        }
        if base.display_name.text != base.browse_name.name {
            design.display_name = Some(base.display_name.text.clone());
        }
        design.description = base.description.as_ref().map(|d| d.text.clone());
        if let Identifier::Numeric(number) = base.node_id.identifier {
            design.numeric_id = Some(number);
        }
        if !class.is_instance() {
            design.base_type = supertype(set, &base.node_id).map(|id| self.name_of(&id));
        }
        if class != DesignClass::Property && class.is_instance() {
            design.type_definition = type_definition.as_ref().map(|id| self.name_of(id));
        }
        design.modelling_rule = base
            .references
            .iter()
            .find(|r| {
                r.is_forward && is_reference_type(set, &r.reference_type, HAS_MODELLING_RULE_ID)
            })
            .and_then(|r| {
                MODELLING_RULES
                    .iter()
                    .find(|(_, id)| NodeId::numeric(0, *id) == r.target)
            })
            .map(|(name, _)| (*name).to_string());
        let parent_link = parent.and_then(|parent| self.parent_link(index, parent));
        if let Some(link) = &parent_link {
            if *link != NodeId::numeric(0, class.default_reference_type()) {
                design.reference_type = Some(self.name_of(link));
            }
        }
        match node {
            UANode::ObjectType(n) => design.is_abstract = n.is_abstract,
            UANode::VariableType(n) => {
                design.is_abstract = n.is_abstract;
                design.data_type = self.name_of_text(&n.data_type);
                design.value_rank = value_rank_name(n.value_rank);
                design.array_dimensions.clone_from(&n.array_dimensions);
            }
            UANode::Variable(n) => {
                design.data_type = self.name_of_text(&n.data_type);
                design.value_rank = value_rank_name(n.value_rank);
                design.array_dimensions.clone_from(&n.array_dimensions);
                design.access_level = access_level_name(n.access_level);
                design.historizing = n.historizing;
            }
            UANode::DataType(n) => {
                design.is_abstract = n.is_abstract;
                if let Some(definition) = &n.definition {
                    design.is_option_set = definition.is_option_set;
                    design.fields = definition
                        .fields
                        .iter()
                        .map(|field| DesignField {
                            data_type: field
                                .value
                                .is_none()
                                .then(|| self.name_of_text(&field.data_type))
                                .flatten(),
                            value_rank: value_rank_name(field.value_rank),
                            identifier: field.value,
                            is_optional: field.is_optional,
                            description: field.descriptions.first().map(|d| d.text.clone()),
                            ..DesignField::new(field.name.clone())
                        })
                        .collect();
                }
            }
            UANode::ReferenceType(n) => {
                design.is_abstract = n.is_abstract;
                design.symmetric = n.symmetric;
                design.inverse_name = n.inverse_name.as_ref().map(|t| t.text.clone());
            }
            UANode::Method(_) => {
                let arguments = method_arguments(set, &base.node_id);
                let convert = |arguments: Option<Vec<Argument>>| -> Vec<DesignField> {
                    arguments
                        .unwrap_or_default()
                        .into_iter()
                        .map(|argument| DesignField {
                            data_type: self.name_of_text(&argument.data_type),
                            value_rank: value_rank_name(argument.value_rank),
                            description: argument.description.map(|d| d.text),
                            ..DesignField::new(argument.name)
                        })
                        .collect()
                };
                design.input_arguments = convert(arguments.input);
                design.output_arguments = convert(arguments.output);
            }
            UANode::Object(_) => {}
        }
        let children = self.children_of.get(&index).cloned().unwrap_or_default();
        design.references = base
            .references
            .iter()
            .filter(|r| !self.is_implied(node, r, parent, &children))
            .map(|r| DesignReference {
                reference_type: self
                    .name_of_text(&r.reference_type)
                    .unwrap_or_else(|| DesignName::new("", r.reference_type.clone())),
                target: self.name_of(&r.target),
                is_inverse: !r.is_forward,
            })
            .collect();
        design.children = children
            .into_iter()
            .filter_map(|child| self.node(child, Some(index)))
            .collect();
        Some(design)
    }

    /// 親と子をつなぐ階層参照の型
    fn parent_link(&self, child: usize, parent: usize) -> Option<NodeId> {
        let set = self.set;
        let (child_node, parent_node) = (&set.nodes[child], &set.nodes[parent]);
        let up = child_node
            .base()
            .references
            .iter()
            .find(|r| !r.is_forward && r.target == *parent_node.node_id());
        let down = parent_node
            .base()
            .references
            .iter()
            .find(|r| r.is_forward && r.target == *child_node.node_id());
        up.or(down)
            .and_then(|r| set.resolve_node_id(&r.reference_type).ok())
    }

    /// ModelDesign の属性・入れ子で表す参照か
    fn is_implied(
        &self,
        node: &UANode,
        reference: &Reference,
        parent: Option<usize>,
        children: &[usize],
    ) -> bool {
        let set = self.set;
        let is = |id: u32| is_reference_type(set, &reference.reference_type, id);
        if is(HAS_SUBTYPE_ID) || is(HAS_ENCODING_ID) {
            return true;
        }
        if reference.is_forward && (is(HAS_TYPE_DEFINITION_ID) || is(HAS_MODELLING_RULE_ID)) {
            return true;
        }
        let target = self.index_of.get(&reference.target).copied();
        if target.is_some_and(|t| self.skipped.contains(&t)) {
            return true;
        }
        let hierarchical = is_hierarchical_reference_type(set, &reference.reference_type);
        let to_parent = !reference.is_forward && target.is_some() && target == parent;
        let to_child = reference.is_forward && target.is_some_and(|t| children.contains(&t));
        let _ = node;
        hierarchical && (to_parent || to_child)
    }
}

/// BrowseName から ModelDesign の SymbolicName（空白は除く）
fn symbolic_name(browse_name: &str) -> String {
    browse_name.chars().filter(|c| !c.is_whitespace()).collect()
}

/// ModelDesign のファイルのパスから、作った NodeSet を保存するときの既定のファイル名を決める
/// （`Boiler.ModelDesign.xml` → `Boiler.NodeSet2.xml`）
pub fn nodeset_file_name(path: &str) -> String {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let mut stem = file;
    for suffix in [".xml", ".modeldesign"] {
        if stem.len() >= suffix.len()
            && stem[stem.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
        {
            stem = &stem[..stem.len() - suffix.len()];
        }
    }
    let stem = if stem.is_empty() { "Model" } else { stem };
    format!("{stem}.NodeSet2.xml")
}

/// ModelDesign から NodeSet を作る。NumericId の無いノードには空いている番号を割り当てる。
/// 解決できなかった名前（標準のノード表に無い `ua:` の名前、ほかの名前空間の名前など）も返す
pub fn from_model_design(design: &ModelDesign) -> (NodeSet, Vec<String>) {
    let mut set = new_nodeset(&design.target_namespace).unwrap_or_else(|_| NodeSet {
        namespace_uris: vec![design.target_namespace.clone()],
        ..NodeSet::default()
    });
    set.namespace_uris.extend(
        design
            .namespaces
            .iter()
            .filter(|uri| **uri != design.target_namespace && uri.as_str() != UA_NAMESPACE)
            .cloned(),
    );
    if let Some(model) = set.models.first_mut() {
        model.version.clone_from(&design.target_version);
        if design.target_version.is_none() {
            model.version = Some("1.0.0".into());
        }
        model
            .publication_date
            .clone_from(&design.target_publication_date);
    }
    let mut reader = DesignReader {
        target: design.target_namespace.clone(),
        ids: HashMap::new(),
        unresolved: Vec::new(),
    };
    let mut items = Vec::new();
    collect(&design.nodes, None, None, &mut items);
    let used: HashSet<u32> = items
        .iter()
        .filter_map(|item| item.node.numeric_id)
        .collect();
    let mut next = 1;
    for item in &items {
        let number = item.node.numeric_id.unwrap_or_else(|| {
            while used.contains(&next) {
                next += 1;
            }
            next += 1;
            next - 1
        });
        reader
            .ids
            .insert(item.symbolic_id.clone(), NodeId::numeric(1, number));
    }
    let nodes: Vec<UANode> = items
        .iter()
        .map(|item| reader.node(&set, item, &items))
        .collect();
    set.nodes = nodes;
    for item in &items {
        reader.finish(&mut set, item);
    }
    add_mandatory_children(&mut set, &items, &reader.ids);
    (set, reader.unresolved)
}

/// UA-ModelCompiler と同じく、インスタンスに型の Mandatory な子のうち書いていないものを補う。
/// 型の中のインスタンス宣言を先に補い（補った子も Mandatory にする）、ほかのインスタンスはその後にする
fn add_mandatory_children(
    set: &mut NodeSet,
    items: &[DesignItem<'_>],
    ids: &HashMap<String, NodeId>,
) {
    let library = ReferenceLibrary::default();
    let inside_type = |mut index: usize| {
        while let Some(parent) = items[index].parent {
            if !items[parent].node.class.is_instance() {
                return true;
            }
            index = parent;
        }
        false
    };
    for in_type in [true, false] {
        for (index, item) in items.iter().enumerate() {
            if !item.node.class.is_instance() || inside_type(index) != in_type {
                continue;
            }
            let node_id = &ids[&item.symbolic_id];
            let type_id = set
                .find_node(node_id)
                .and_then(|node| type_definition(set, node));
            if let Some(type_id) = type_id {
                // 型が NodeSet に無ければ（標準の型など）何もしない
                let _ = add_mandatory_members(set, &library, node_id, &type_id, in_type);
            }
        }
    }
}

/// 入れ子をたどった ModelDesign のノード
struct DesignItem<'a> {
    node: &'a DesignNode,
    symbolic_id: String,
    parent: Option<usize>,
}

fn collect<'a>(
    nodes: &'a [DesignNode],
    parent: Option<usize>,
    prefix: Option<&str>,
    items: &mut Vec<DesignItem<'a>>,
) {
    for node in nodes {
        let symbolic_id = match prefix {
            Some(prefix) => format!("{prefix}_{}", node.symbolic_name),
            None => node.symbolic_name.clone(),
        };
        let index = items.len();
        items.push(DesignItem {
            node,
            symbolic_id: symbolic_id.clone(),
            parent,
        });
        collect(&node.children, Some(index), Some(&symbolic_id), items);
    }
}

struct DesignReader {
    target: String,
    ids: HashMap<String, NodeId>,
    unresolved: Vec<String>,
}

impl DesignReader {
    fn resolve(&mut self, name: &DesignName) -> Option<NodeId> {
        let found = if name.namespace == UA_NAMESPACE {
            STANDARD_NAMES
                .iter()
                .find(|(n, _)| *n == name.name)
                .map(|(_, id)| NodeId::numeric(0, *id))
                .or_else(|| {
                    NodeId::parse(&name.name)
                        .ok()
                        .filter(|id| id.namespace_index == 0)
                })
        } else if name.namespace == self.target {
            self.ids.get(&name.name).cloned()
        } else {
            None
        };
        if found.is_none() {
            let text = if name.namespace == UA_NAMESPACE {
                format!("ua:{}", name.name)
            } else if name.namespace.is_empty() {
                name.name.clone()
            } else {
                format!("{}:{}", name.namespace, name.name)
            };
            if !self.unresolved.contains(&text) {
                self.unresolved.push(text);
            }
        }
        found
    }

    /// 名前を NodeId にする。解決できなければ `fallback`（ns=0 の数値 NodeId）
    fn resolve_or(&mut self, name: Option<&DesignName>, fallback: u32) -> NodeId {
        name.and_then(|name| self.resolve(name))
            .unwrap_or_else(|| NodeId::numeric(0, fallback))
    }

    fn node(&mut self, set: &NodeSet, item: &DesignItem<'_>, items: &[DesignItem<'_>]) -> UANode {
        let design = item.node;
        let node_id = self.ids[&item.symbolic_id].clone();
        let browse_name = design
            .browse_name
            .clone()
            .unwrap_or_else(|| design.symbolic_name.clone());
        let mut base = NodeBase::new(node_id, QualifiedName::new(1, browse_name));
        if let Some(display_name) = &design.display_name {
            base.display_name = LocalizedText::new(display_name.clone());
        }
        base.description = design.description.clone().map(LocalizedText::new);
        let parent = item.parent.map(|p| self.ids[&items[p].symbolic_id].clone());
        let reference = |reference_type: &NodeId, target: NodeId, is_forward: bool| Reference {
            reference_type: type_text(set, reference_type),
            is_forward,
            target,
        };
        if let Some(parent) = &parent {
            let link = self.resolve_or(
                design.reference_type.as_ref(),
                design.class.default_reference_type(),
            );
            base.references
                .push(reference(&link, parent.clone(), false));
        }
        if !design.class.is_instance() {
            let default_base = match design.class {
                DesignClass::ObjectType => 58,
                DesignClass::VariableType => 63,
                DesignClass::DataType => 24,
                _ => 31,
            };
            let base_type = self.resolve_or(design.base_type.as_ref(), default_base);
            base.references.push(reference(
                &NodeId::numeric(0, HAS_SUBTYPE_ID),
                base_type,
                false,
            ));
        }
        let default_type_definition = match design.class {
            DesignClass::Object => Some(58),
            DesignClass::Variable => Some(63),
            DesignClass::Property => Some(PROPERTY_TYPE_ID),
            _ => None,
        };
        if let Some(default) = default_type_definition {
            let type_definition = if design.class == DesignClass::Property {
                NodeId::numeric(0, default)
            } else {
                self.resolve_or(design.type_definition.as_ref(), default)
            };
            base.references.push(reference(
                &NodeId::numeric(0, HAS_TYPE_DEFINITION_ID),
                type_definition,
                true,
            ));
        }
        if let Some(rule) = &design.modelling_rule {
            match MODELLING_RULES.iter().find(|(name, _)| name == rule) {
                Some((_, id)) => base.references.push(reference(
                    &NodeId::numeric(0, HAS_MODELLING_RULE_ID),
                    NodeId::numeric(0, *id),
                    true,
                )),
                None => {
                    let text = format!("ModellingRule {rule}");
                    if !self.unresolved.contains(&text) {
                        self.unresolved.push(text);
                    }
                }
            }
        }
        for extra in &design.references {
            let reference_type = self.resolve(&extra.reference_type);
            let target = self.resolve(&extra.target);
            if let (Some(reference_type), Some(target)) = (reference_type, target) {
                base.references
                    .push(reference(&reference_type, target, !extra.is_inverse));
            }
        }
        let data_type = |reader: &mut Self| {
            let id = reader.resolve_or(design.data_type.as_ref(), 24);
            type_text(set, &id)
        };
        let value_rank = value_rank_of(
            design.value_rank.as_deref(),
            design.array_dimensions.as_deref(),
        );
        match design.class {
            DesignClass::ObjectType => UANode::ObjectType(UAObjectType {
                base,
                is_abstract: design.is_abstract,
            }),
            DesignClass::VariableType => UANode::VariableType(UAVariableType {
                base,
                data_type: data_type(self),
                value_rank,
                array_dimensions: design.array_dimensions.clone(),
                is_abstract: design.is_abstract,
                value: None,
            }),
            DesignClass::DataType => UANode::DataType(UADataType {
                base,
                is_abstract: design.is_abstract,
                definition: None,
            }),
            DesignClass::ReferenceType => UANode::ReferenceType(UAReferenceType {
                base,
                is_abstract: design.is_abstract,
                symmetric: design.symmetric,
                inverse_name: design.inverse_name.clone().map(LocalizedText::new),
                additional_inverse_names: Vec::new(),
            }),
            DesignClass::Object => UANode::Object(UAObject {
                base,
                parent_node_id: parent,
                event_notifier: 0,
            }),
            DesignClass::Variable | DesignClass::Property => {
                let access_level = access_level_of(design.access_level.as_deref());
                UANode::Variable(UAVariable {
                    base,
                    parent_node_id: parent,
                    data_type: data_type(self),
                    value_rank,
                    array_dimensions: design.array_dimensions.clone(),
                    access_level,
                    user_access_level: access_level,
                    historizing: design.historizing,
                    minimum_sampling_interval: None,
                    value: None,
                })
            }
            DesignClass::Method => UANode::Method(UAMethod {
                base,
                parent_node_id: parent,
                executable: true,
                method_declaration_id: None,
            }),
        }
    }

    /// すべてのノードを作った後に、DataType の定義と Method の引数を書く
    fn finish(&mut self, set: &mut NodeSet, item: &DesignItem<'_>) {
        let design = item.node;
        let node_id = self.ids[&item.symbolic_id].clone();
        if design.class == DesignClass::DataType && !design.fields.is_empty() {
            let fields: Vec<DataTypeField> = design
                .fields
                .iter()
                .map(|field| self.field(set, field))
                .collect();
            let is_union = supertype(set, &node_id) == Some(NodeId::numeric(0, UNION_ID));
            if let Some(UANode::DataType(data_type)) =
                set.nodes.iter_mut().find(|n| *n.node_id() == node_id)
            {
                let mut definition =
                    DataTypeDefinition::new(data_type.base.browse_name.to_string());
                definition.is_option_set = design.is_option_set;
                definition.is_union = is_union;
                definition.fields.clone_from(&fields);
                data_type.definition = Some(definition);
            }
            if definition_kind(set, &node_id) == Some(DefinitionKind::Enumeration) {
                // 値が 0 から順に並んでいれば EnumStrings、そうでなければ EnumValues
                let sequential = fields.iter().enumerate().all(|(position, field)| {
                    field.value.and_then(|v| usize::try_from(v).ok()) == Some(position)
                });
                let (name, data_type) = if sequential {
                    ("EnumStrings", LOCALIZED_TEXT_ID)
                } else {
                    ("EnumValues", ENUM_VALUE_TYPE_ID)
                };
                add_property(set, &node_id, name, data_type);
                let _ = update_definition(set, &node_id, fields);
            }
        }
        if design.class == DesignClass::Method {
            for (direction, arguments) in [
                (ArgumentDirection::Input, &design.input_arguments),
                (ArgumentDirection::Output, &design.output_arguments),
            ] {
                if arguments.is_empty() {
                    continue;
                }
                let arguments: Vec<Argument> = arguments
                    .iter()
                    .map(|field| {
                        let field = self.field(set, field);
                        Argument {
                            name: field.name,
                            data_type: field.data_type,
                            value_rank: field.value_rank,
                            array_dimensions: None,
                            description: field.descriptions.into_iter().next(),
                        }
                    })
                    .collect();
                let _ = update_method_arguments(set, &node_id, direction, arguments);
            }
        }
    }

    fn field(&mut self, set: &NodeSet, field: &DesignField) -> DataTypeField {
        let mut converted = DataTypeField::new(field.name.clone());
        if let Some(data_type) = &field.data_type {
            if let Some(id) = self.resolve(data_type) {
                converted.data_type = type_text(set, &id);
            }
        }
        converted.value_rank = value_rank_of(field.value_rank.as_deref(), None);
        converted.value = field.identifier;
        converted.is_optional = field.is_optional;
        converted.descriptions = field
            .description
            .iter()
            .map(|text| LocalizedText::new(text.clone()))
            .collect();
        converted
    }
}

/// `parent` に、値の無い標準のプロパティ（BrowseName は ns=0）を、空いている番号で加える
fn add_property(set: &mut NodeSet, parent: &NodeId, name: &str, data_type: u32) {
    let next = set
        .nodes
        .iter()
        .filter(|node| node.node_id().namespace_index == parent.namespace_index)
        .filter_map(|node| match node.node_id().identifier {
            Identifier::Numeric(number) => Some(number),
            _ => None,
        })
        .max()
        .unwrap_or(0)
        + 1;
    let node_id = NodeId::numeric(parent.namespace_index, next);
    let mut base = NodeBase::new(node_id.clone(), QualifiedName::new(0, name));
    base.references = vec![
        Reference {
            reference_type: type_text(set, &NodeId::numeric(0, HAS_PROPERTY_ID)),
            is_forward: false,
            target: parent.clone(),
        },
        Reference {
            reference_type: type_text(set, &NodeId::numeric(0, HAS_TYPE_DEFINITION_ID)),
            is_forward: true,
            target: NodeId::numeric(0, PROPERTY_TYPE_ID),
        },
    ];
    set.nodes.push(UANode::Variable(UAVariable {
        base,
        parent_node_id: Some(parent.clone()),
        data_type: type_text(set, &NodeId::numeric(0, data_type)),
        value_rank: 1,
        array_dimensions: None,
        access_level: 1,
        user_access_level: 1,
        historizing: false,
        minimum_sampling_interval: None,
        value: None,
    }));
}

/// 参照型・DataType の書き方（標準の Alias があればその名前）
fn type_text(set: &NodeSet, id: &NodeId) -> String {
    set.aliases
        .iter()
        .find(|alias| alias.node_id == *id)
        .map_or_else(|| id.to_string(), |alias| alias.alias.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri></NamespaceUris>
  <Models><Model ModelUri="urn:boiler" Version="2.1.0" PublicationDate="2026-01-02T00:00:00Z"/></Models>
  <Aliases>
    <Alias Alias="HasComponent">i=47</Alias><Alias Alias="HasProperty">i=46</Alias>
    <Alias Alias="HasSubtype">i=45</Alias><Alias Alias="HasTypeDefinition">i=40</Alias>
    <Alias Alias="HasModellingRule">i=37</Alias><Alias Alias="Organizes">i=35</Alias>
  </Aliases>
  <UAObjectType NodeId="ns=1;i=1" BrowseName="1:BoilerType" IsAbstract="true">
    <DisplayName>Boiler type</DisplayName>
    <Description>A boiler</Description>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
    </References>
  </UAObjectType>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Drum" ParentNodeId="ns=1;i=1">
    <DisplayName>Drum</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=58</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=3" BrowseName="1:Level" ParentNodeId="ns=1;i=2" DataType="i=11" ValueRank="1" AccessLevel="3">
    <DisplayName>Level</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=2</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=2368</Reference>
      <Reference ReferenceType="HasModellingRule">i=80</Reference>
    </References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=4" BrowseName="1:Serial Number" ParentNodeId="ns=1;i=1" DataType="String">
    <DisplayName>Serial Number</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=68</Reference>
    </References>
  </UAVariable>
  <UAMethod NodeId="ns=1;i=5" BrowseName="1:Start" ParentNodeId="ns=1;i=1">
    <DisplayName>Start</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference>
      <Reference ReferenceType="HasProperty">ns=1;i=6</Reference>
    </References>
  </UAMethod>
  <UAVariable NodeId="ns=1;i=6" BrowseName="InputArguments" ParentNodeId="ns=1;i=5" DataType="i=296" ValueRank="1" ArrayDimensions="1">
    <DisplayName>InputArguments</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=68</Reference></References>
    <Value>
      <ListOfExtensionObject xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd">
        <ExtensionObject>
          <TypeId><Identifier>i=297</Identifier></TypeId>
          <Body><Argument><Name>Speed</Name><DataType><Identifier>i=11</Identifier></DataType><ValueRank>-1</ValueRank></Argument></Body>
        </ExtensionObject>
      </ListOfExtensionObject>
    </Value>
  </UAVariable>
  <UADataType NodeId="ns=1;i=10" BrowseName="1:Mode">
    <DisplayName>Mode</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
    <Definition Name="1:Mode"><Field Name="Off" Value="0"/><Field Name="On" Value="1"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=11" BrowseName="1:Settings">
    <DisplayName>Settings</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:Settings">
      <Field Name="Mode" DataType="ns=1;i=10"><Description>Operating mode</Description></Field>
      <Field Name="Limits" DataType="i=11" ValueRank="1" IsOptional="true"/>
    </Definition>
  </UADataType>
  <UAReferenceType NodeId="ns=1;i=20" BrowseName="1:Feeds">
    <DisplayName>Feeds</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=32</Reference></References>
    <InverseName>FedBy</InverseName>
  </UAReferenceType>
  <UAObject NodeId="ns=1;i=30" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasTypeDefinition">ns=1;i=1</Reference>
      <Reference ReferenceType="ns=1;i=20">ns=2;i=7</Reference>
    </References>
  </UAObject>
</UANodeSet>"#;

    fn set() -> NodeSet {
        crate::xml::read_nodeset(XML).unwrap()
    }

    fn ua(name: &str) -> DesignName {
        DesignName::new(UA_NAMESPACE, name)
    }

    fn local(name: &str) -> DesignName {
        DesignName::new("urn:boiler", name)
    }

    #[test]
    fn names_the_nodeset_after_the_model_design_file() {
        assert_eq!(
            nodeset_file_name("/a/Boiler.ModelDesign.xml"),
            "Boiler.NodeSet2.xml"
        );
        assert_eq!(nodeset_file_name("/a/b/Pump.XML"), "Pump.NodeSet2.xml");
        assert_eq!(
            nodeset_file_name("Plant.modeldesign.xml"),
            "Plant.NodeSet2.xml"
        );
        assert_eq!(nodeset_file_name("Design"), "Design.NodeSet2.xml");
        assert_eq!(nodeset_file_name("/a/.xml"), "Model.NodeSet2.xml");
    }

    #[test]
    fn writes_types_with_their_children_fields_and_arguments() {
        let design = to_model_design(&set());
        assert_eq!(design.target_namespace, "urn:boiler");
        assert_eq!(design.target_version.as_deref(), Some("2.1.0"));
        assert_eq!(
            design.target_publication_date.as_deref(),
            Some("2026-01-02T00:00:00Z")
        );
        let names: Vec<&str> = design
            .nodes
            .iter()
            .map(|n| n.symbolic_name.as_str())
            .collect();
        assert_eq!(names, ["BoilerType", "Mode", "Settings", "Feeds", "Plant"]);

        let boiler = &design.nodes[0];
        assert_eq!(boiler.class, DesignClass::ObjectType);
        assert_eq!(boiler.numeric_id, Some(1));
        assert!(boiler.is_abstract);
        assert_eq!(boiler.display_name.as_deref(), Some("Boiler type"));
        assert_eq!(boiler.description.as_deref(), Some("A boiler"));
        assert_eq!(boiler.base_type, Some(ua("BaseObjectType")));
        assert!(boiler.references.is_empty());
        let children: Vec<(&str, DesignClass)> = boiler
            .children
            .iter()
            .map(|c| (c.symbolic_name.as_str(), c.class))
            .collect();
        assert_eq!(
            children,
            [
                ("Drum", DesignClass::Object),
                ("SerialNumber", DesignClass::Property),
                ("Start", DesignClass::Method)
            ]
        );
        let drum = &boiler.children[0];
        assert_eq!(drum.type_definition, Some(ua("BaseObjectType")));
        assert_eq!(drum.modelling_rule.as_deref(), Some("Mandatory"));
        assert_eq!(drum.reference_type, None, "HasComponent is the default");
        let level = &drum.children[0];
        assert_eq!(level.class, DesignClass::Variable);
        assert_eq!(level.data_type, Some(ua("Double")));
        assert_eq!(level.value_rank.as_deref(), Some("Array"));
        assert_eq!(level.access_level.as_deref(), Some("ReadWrite"));
        assert_eq!(level.type_definition, Some(ua("AnalogItemType")));
        assert_eq!(level.modelling_rule.as_deref(), Some("Optional"));
        let serial = &boiler.children[1];
        assert_eq!(serial.browse_name.as_deref(), Some("Serial Number"));
        assert_eq!(serial.data_type, Some(ua("String")));
        assert_eq!(serial.type_definition, None);
        let start = &boiler.children[2];
        assert!(start.children.is_empty(), "arguments are not children");
        assert_eq!(
            start.input_arguments,
            [DesignField {
                data_type: Some(ua("Double")),
                ..DesignField::new("Speed")
            }]
        );

        let mode = &design.nodes[1];
        assert_eq!(mode.base_type, Some(ua("Enumeration")));
        assert_eq!(
            mode.fields,
            [
                DesignField {
                    identifier: Some(0),
                    ..DesignField::new("Off")
                },
                DesignField {
                    identifier: Some(1),
                    ..DesignField::new("On")
                }
            ]
        );
        let settings = &design.nodes[2];
        assert_eq!(
            settings.fields,
            [
                DesignField {
                    data_type: Some(local("Mode")),
                    description: Some("Operating mode".into()),
                    ..DesignField::new("Mode")
                },
                DesignField {
                    data_type: Some(ua("Double")),
                    value_rank: Some("Array".into()),
                    is_optional: true,
                    ..DesignField::new("Limits")
                }
            ]
        );
        let feeds = &design.nodes[3];
        assert_eq!(feeds.inverse_name.as_deref(), Some("FedBy"));
        assert_eq!(feeds.base_type, Some(ua("NonHierarchicalReferences")));

        let plant = &design.nodes[4];
        assert_eq!(plant.type_definition, Some(local("BoilerType")));
        assert_eq!(
            plant.references,
            [
                DesignReference {
                    reference_type: ua("Organizes"),
                    target: ua("ObjectsFolder"),
                    is_inverse: true,
                },
                DesignReference {
                    reference_type: local("Feeds"),
                    target: DesignName::new("", "ns=2;i=7"),
                    is_inverse: false,
                }
            ]
        );
    }

    #[test]
    fn reads_a_design_back_into_the_same_nodes() {
        let original = set();
        let (read, unresolved) = from_model_design(&to_model_design(&original));
        assert_eq!(unresolved, ["ns=2;i=7"]);
        assert_eq!(read.namespace_uris, ["urn:boiler"]);
        assert_eq!(read.models[0].version.as_deref(), Some("2.1.0"));
        let summary = |set: &NodeSet| {
            // 引数・EnumStrings のプロパティは作り直すので NodeId が変わる
            let mut nodes: Vec<(String, String, String)> = set
                .nodes
                .iter()
                .filter(|n| {
                    !["InputArguments", "EnumStrings"].contains(&n.base().browse_name.name.as_str())
                })
                .map(|n| {
                    (
                        n.node_id().to_string(),
                        n.base().browse_name.to_string(),
                        format!("{:?}", n.node_class()),
                    )
                })
                .collect();
            nodes.sort();
            nodes
        };
        // 元の Plant に無かった、型の Mandatory な子 Drum は読むときに補われる
        let mut expected = summary(&original);
        expected.push(("ns=1;i=33".into(), "1:Drum".into(), "Object".into()));
        expected.sort();
        assert_eq!(summary(&read), expected);

        let id = |raw: &str| NodeId::parse(raw).unwrap();
        let level = read.find_node(&id("ns=1;i=3")).unwrap();
        let UANode::Variable(level) = level else {
            panic!("Level is not a Variable");
        };
        assert_eq!(level.data_type, "Double");
        assert_eq!(level.value_rank, 1);
        assert_eq!(level.access_level, 3);
        assert_eq!(level.parent_node_id, Some(id("ns=1;i=2")));
        assert_eq!(
            super::super::type_attributes::modelling_rule(
                &read,
                read.find_node(&id("ns=1;i=3")).unwrap()
            ),
            Some(crate::domain::type_attributes::ModellingRule::Optional)
        );
        // 引数・列挙型の EnumStrings は作り直す
        let arguments = super::super::method_arguments(&read, &id("ns=1;i=5"));
        assert_eq!(arguments.input.unwrap()[0].name, "Speed");
        assert!(read
            .nodes
            .iter()
            .any(|n| n.base().browse_name.name == "EnumStrings"));
        let UANode::DataType(settings) = read.find_node(&id("ns=1;i=11")).unwrap() else {
            panic!("Settings is not a DataType");
        };
        let fields = &settings.definition.as_ref().unwrap().fields;
        assert_eq!(fields[0].data_type, "ns=1;i=10");
        assert!(fields[1].is_optional);
        let UANode::ReferenceType(feeds) = read.find_node(&id("ns=1;i=20")).unwrap() else {
            panic!("Feeds is not a ReferenceType");
        };
        assert_eq!(feeds.inverse_name.as_ref().unwrap().text, "FedBy");
        let plant = read.find_node(&id("ns=1;i=30")).unwrap();
        assert!(plant
            .base()
            .references
            .iter()
            .any(|r| !r.is_forward && r.target == NodeId::numeric(0, 85)));
    }

    #[test]
    fn a_parent_cycle_does_not_recurse_forever() {
        // A and B are each other's HasComponent parent; C refers to A
        let xml = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:cycle</Uri></NamespaceUris>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:A"><DisplayName>A</DisplayName>
    <References><Reference ReferenceType="i=47">ns=1;i=2</Reference><Reference ReferenceType="i=40">i=58</Reference></References>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:B"><DisplayName>B</DisplayName>
    <References><Reference ReferenceType="i=47">ns=1;i=1</Reference><Reference ReferenceType="i=40">i=58</Reference></References>
  </UAObject>
  <UAObject NodeId="ns=1;i=3" BrowseName="1:C"><DisplayName>C</DisplayName>
    <References><Reference ReferenceType="i=35">ns=1;i=1</Reference><Reference ReferenceType="i=40">i=58</Reference></References>
  </UAObject>
</UANodeSet>"#;
        let design = to_model_design(&crate::xml::read_nodeset(xml).unwrap());
        let c = design
            .nodes
            .iter()
            .find(|node| node.symbolic_name == "C")
            .unwrap();
        let targets: Vec<&str> = c
            .references
            .iter()
            .map(|r| r.target.name.as_str())
            .collect();
        assert!(targets.contains(&"B_A"), "{targets:?}");
    }

    #[test]
    fn instances_get_the_mandatory_children_of_their_type() {
        let mandatory = |class, name: &str| {
            let mut node = DesignNode::new(class, name);
            node.modelling_rule = Some("Mandatory".into());
            node
        };
        let mut motor_type = DesignNode::new(DesignClass::ObjectType, "MotorType");
        let mut speed = mandatory(DesignClass::Variable, "Speed");
        speed.data_type = Some(ua("Double"));
        motor_type.children.push(speed);
        let mut boiler_type = DesignNode::new(DesignClass::ObjectType, "BoilerType");
        let mut motor = mandatory(DesignClass::Object, "Motor");
        motor.type_definition = Some(DesignName::new("urn:b", "MotorType"));
        let mut valve = DesignNode::new(DesignClass::Object, "Valve");
        valve.modelling_rule = Some("Optional".into());
        boiler_type.children = vec![motor, valve, mandatory(DesignClass::Property, "Serial")];
        let mut boiler = DesignNode::new(DesignClass::Object, "Boiler1");
        boiler.type_definition = Some(DesignName::new("urn:b", "BoilerType"));
        // 書いてある子はそのまま使う
        let mut serial = DesignNode::new(DesignClass::Property, "Serial");
        serial.numeric_id = Some(100);
        boiler.children.push(serial);
        let design = ModelDesign {
            target_namespace: "urn:b".into(),
            target_version: None,
            target_publication_date: None,
            namespaces: vec![],
            // インスタンスを型より先に書いても補う
            nodes: vec![boiler, boiler_type, motor_type],
        };
        let (set, unresolved) = from_model_design(&design);
        assert!(unresolved.is_empty(), "{unresolved:?}");
        let issues = crate::domain::validation::validate(&set);
        assert!(issues.is_empty(), "{issues:?}");
        let paths: Vec<String> = set
            .nodes
            .iter()
            .map(|node| {
                let parent = node
                    .base()
                    .references
                    .iter()
                    .find(|r| !r.is_forward)
                    .and_then(|r| set.find_node(&r.target))
                    .map_or(String::new(), |p| format!("{}/", p.base().browse_name.name));
                format!("{parent}{}", node.base().browse_name.name)
            })
            .collect();
        for path in ["Boiler1/Serial", "Boiler1/Motor", "Motor/Speed"] {
            assert_eq!(
                paths.iter().filter(|p| *p == path).count(),
                if path == "Motor/Speed" { 2 } else { 1 },
                "{path} in {paths:?}"
            );
        }
        assert!(!paths.iter().any(|p| p == "Boiler1/Valve"), "{paths:?}");
    }

    #[test]
    fn numbers_nodes_without_an_id_and_lists_names_it_cannot_resolve() {
        let mut pump = DesignNode::new(DesignClass::ObjectType, "PumpType");
        pump.numeric_id = Some(2);
        let mut speed = DesignNode::new(DesignClass::Variable, "Speed");
        speed.data_type = Some(ua("NoSuchType"));
        speed.value_rank = Some("OneOrMoreDimensions".into());
        speed.access_level = Some("Write".into());
        speed.modelling_rule = Some("Sometimes".into());
        pump.children.push(speed);
        let mut motor = DesignNode::new(DesignClass::Object, "Motor");
        motor.type_definition = Some(DesignName::new("urn:other", "MotorType"));
        motor.reference_type = Some(ua("HasOrderedComponent"));
        pump.children.push(motor);
        let design = ModelDesign {
            target_namespace: "urn:pump".into(),
            target_version: None,
            target_publication_date: None,
            namespaces: vec!["urn:other".into()],
            nodes: vec![pump],
        };
        let (set, unresolved) = from_model_design(&design);
        assert_eq!(set.namespace_uris, ["urn:pump", "urn:other"]);
        assert_eq!(
            unresolved,
            [
                "ModellingRule Sometimes",
                "ua:NoSuchType",
                "urn:other:MotorType"
            ]
        );
        let ids: Vec<String> = set.nodes.iter().map(|n| n.node_id().to_string()).collect();
        assert_eq!(ids, ["ns=1;i=2", "ns=1;i=1", "ns=1;i=3"]);
        let UANode::Variable(speed) = &set.nodes[1] else {
            panic!("Speed is not a Variable");
        };
        assert_eq!(speed.data_type, "i=24", "BaseDataType when unresolved");
        assert_eq!(speed.value_rank, 0);
        assert_eq!(speed.access_level, 2);
        let motor = &set.nodes[2];
        assert_eq!(
            motor.base().references[0].reference_type,
            "HasOrderedComponent"
        );
        // 型の分からないインスタンスは BaseObjectType
        assert!(motor
            .base()
            .references
            .iter()
            .any(|r| r.target == NodeId::numeric(0, 58)));
    }

    #[test]
    fn maps_value_ranks_and_access_levels_both_ways() {
        for (rank, name) in [
            (-1, None),
            (1, Some("Array")),
            (0, Some("OneOrMoreDimensions")),
            (-2, Some("ScalarOrArray")),
            (-3, Some("ScalarOrOneDimension")),
        ] {
            assert_eq!(value_rank_name(rank), name.map(String::from));
            assert_eq!(value_rank_of(name, None), rank);
        }
        assert_eq!(value_rank_name(2), Some("Array".into()));
        assert_eq!(value_rank_of(Some("Array"), Some("0,0")), 2);
        assert_eq!(value_rank_of(Some("Scalar"), None), -1);
        for (level, name) in [
            (1, None),
            (0, Some("None")),
            (2, Some("Write")),
            (3, Some("ReadWrite")),
            (5, Some("HistoryRead")),
            (15, Some("HistoryReadWrite")),
        ] {
            assert_eq!(access_level_name(level), name.map(String::from));
            assert_eq!(access_level_of(name), level);
        }
    }
}
