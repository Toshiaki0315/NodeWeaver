//! DataType の定義（Structure・Union の Field、Enumeration・OptionSet の値）の判定と編集

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::editor::{normalize_array_dimensions, EditError, MIN_VALUE_RANK};
use super::instantiate::{supertype, Types};
use super::lookup::node_position;
use super::method_arguments::data_type_id;
use super::property::find_property;
use super::reference_type::is_reference_type;
use super::standard_ids::{ENUMERATION_ID, HAS_SUBTYPE_ID, STRUCTURE_ID, UNION_ID};
use super::{
    DataTypeDefinition, DataTypeField, Identifier, LocalizedText, NodeId, NodeSet, QualifiedName,
    UADataType, UANode,
};
use crate::xml::enum_values::{enum_strings_xml, enum_values_xml, EnumValue};

/// 定義の種類を決める標準の DataType（ns=0 の数値 NodeId）
const OPTION_SET_STRUCTURE_ID: u32 = 12755;

/// 定義を持てる DataType の種類
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DefinitionKind {
    Structure,
    Union,
    Enumeration,
    OptionSet,
}

/// 標準の DataType のうち、サブタイプの定義の種類が決まるもの
fn standard_kind(data_type: &NodeId) -> Option<DefinitionKind> {
    match data_type {
        NodeId {
            namespace_index: 0,
            identifier: Identifier::Numeric(id),
        } => match *id {
            STRUCTURE_ID | OPTION_SET_STRUCTURE_ID => Some(DefinitionKind::Structure),
            UNION_ID => Some(DefinitionKind::Union),
            ENUMERATION_ID => Some(DefinitionKind::Enumeration),
            _ => None,
        },
        _ => None,
    }
}

/// `data_type` が定義を持てる種類か。上位の型をたどって標準の型で判定し、
/// たどれなければ（上位の型が NodeSet に無い）既存の定義の内容で判定する
pub fn definition_kind(set: &NodeSet, data_type: &NodeId) -> Option<DefinitionKind> {
    let Some(UANode::DataType(node)) = set.find_node(data_type) else {
        return None;
    };
    kind_of(
        node,
        |id| supertype(set, id),
        |id| set.find_node(id).is_some(),
    )
}

/// `type_id` の上位の型のうち、定義を持つ DataType とそのフィールド（最も上位の型から）。
/// NodeId は編集中の NodeSet のものに直す（直せない DataType は空文字）。継承が循環していれば空
pub(super) fn parent_definitions(
    types: &Types<'_>,
    type_id: &NodeId,
) -> Vec<(NodeId, Vec<DataTypeField>)> {
    let mut parents = Vec::new();
    let mut visited = HashSet::from([type_id.clone()]);
    let mut current = type_id.clone();
    while let Some(parent) = types.supertype(&current) {
        if !visited.insert(parent.clone()) {
            return Vec::new();
        }
        if let Some((source, UANode::DataType(node))) = types.find(&parent) {
            if let Some(definition) = &node.definition {
                let mut fields = definition.fields.clone();
                if let Some((_, mapping)) = source.reference {
                    for field in &mut fields {
                        field.data_type = data_type_id(source.set, &field.data_type)
                            .ok()
                            .and_then(|id| mapping.node_id(&id))
                            .map(|id| id.to_string())
                            .unwrap_or_default();
                    }
                }
                parents.push((parent.clone(), fields));
            }
        }
        current = parent;
    }
    parents.reverse();
    parents
}

/// NodeSet の全ノードの [`definition_kind`]（`nodes` と同じ並び）。上位の型の対応を一度だけ調べる
pub fn definition_kinds(set: &NodeSet) -> Vec<Option<DefinitionKind>> {
    let ids: HashSet<&NodeId> = set.nodes.iter().map(|node| node.node_id()).collect();
    let mut supertypes: HashMap<NodeId, NodeId> = HashMap::new();
    for node in &set.nodes {
        for reference in &node.base().references {
            if !is_reference_type(set, &reference.reference_type, HAS_SUBTYPE_ID) {
                continue;
            }
            let (subtype, parent) = if reference.is_forward {
                (&reference.target, node.node_id())
            } else {
                (node.node_id(), &reference.target)
            };
            supertypes
                .entry(subtype.clone())
                .or_insert_with(|| parent.clone());
        }
    }
    set.nodes
        .iter()
        .map(|node| match node {
            UANode::DataType(data_type) => kind_of(
                data_type,
                |id| supertypes.get(id).cloned(),
                |id| ids.contains(id),
            ),
            _ => None,
        })
        .collect()
}

fn kind_of(
    node: &UADataType,
    supertype_of: impl Fn(&NodeId) -> Option<NodeId>,
    in_set: impl Fn(&NodeId) -> bool,
) -> Option<DefinitionKind> {
    if let Some(definition) = &node.definition {
        if definition.is_option_set {
            return Some(DefinitionKind::OptionSet);
        }
        if definition.is_union {
            return Some(DefinitionKind::Union);
        }
    }
    let mut visited = HashSet::new();
    let mut current = node.base.node_id.clone();
    while visited.insert(current.clone()) {
        let Some(parent) = supertype_of(&current) else {
            break;
        };
        if let Some(kind) = standard_kind(&parent) {
            return Some(kind);
        }
        if !in_set(&parent) {
            if parent.namespace_index == 0 {
                // Structure・Enumeration 以外の標準の型（UInt32 など）のサブタイプ
                return None;
            }
            break;
        }
        current = parent;
    }
    let definition = node.definition.as_ref()?;
    let all_have_values =
        !definition.fields.is_empty() && definition.fields.iter().all(|f| f.value.is_some());
    Some(if all_have_values {
        DefinitionKind::Enumeration
    } else {
        DefinitionKind::Structure
    })
}

/// `data_type` の定義の Field を置き換える。定義が無ければ作る。
/// 列挙型なら EnumValues / EnumStrings プロパティも Field に合わせる
pub(super) fn update_definition(
    set: &mut NodeSet,
    data_type: &NodeId,
    fields: Vec<DataTypeField>,
) -> Result<(), EditError> {
    let index = node_position(set, data_type)?;
    if !matches!(set.nodes[index], UANode::DataType(_)) {
        return Err(EditError::NotADataType(data_type.clone()));
    }
    let kind = definition_kind(set, data_type)
        .ok_or_else(|| EditError::NoDefinition(data_type.clone()))?;
    let fields = normalize_fields(set, kind, fields)?;
    let property_values = match kind {
        DefinitionKind::Enumeration => enum_property_values(set, data_type, &fields)?,
        _ => Vec::new(),
    };

    let count = fields.len().to_string();
    if let UANode::DataType(node) = &mut set.nodes[index] {
        let name = node.base.browse_name.to_string();
        let definition = node
            .definition
            .get_or_insert_with(|| DataTypeDefinition::new(name));
        definition.is_union = kind == DefinitionKind::Union;
        definition.is_option_set = kind == DefinitionKind::OptionSet;
        definition.fields = fields;
    }
    for (property_index, value) in property_values {
        if let UANode::Variable(var) = &mut set.nodes[property_index] {
            var.array_dimensions = Some(count.clone());
            var.value = Some(value);
        }
    }
    Ok(())
}

/// 名前・DataType・値を検証し、保存する形にそろえる。編集しない属性（SymbolicName など）はそのまま残す
fn normalize_fields(
    set: &NodeSet,
    kind: DefinitionKind,
    fields: Vec<DataTypeField>,
) -> Result<Vec<DataTypeField>, EditError> {
    let mut names = HashSet::new();
    let mut values = HashSet::new();
    fields
        .into_iter()
        .map(|mut field| {
            field.name = field.name.trim().to_string();
            if field.name.is_empty() {
                return Err(EditError::EmptyFieldName);
            }
            if !names.insert(field.name.clone()) {
                return Err(EditError::DuplicateFieldName(field.name));
            }
            field
                .display_names
                .retain(|text| !text.text.trim().is_empty());
            field
                .descriptions
                .retain(|text| !text.text.trim().is_empty());
            match kind {
                DefinitionKind::Structure | DefinitionKind::Union => {
                    field.data_type = field_data_type(set, &field.data_type)?;
                    if field.value_rank < MIN_VALUE_RANK {
                        return Err(EditError::InvalidValueRank(field.value_rank));
                    }
                    field.array_dimensions = normalize_array_dimensions(field.array_dimensions)?;
                    field.value = None;
                    field.is_optional &= kind == DefinitionKind::Structure;
                }
                DefinitionKind::Enumeration | DefinitionKind::OptionSet => {
                    let value = field
                        .value
                        .ok_or_else(|| EditError::MissingFieldValue(field.name.clone()))?;
                    if !values.insert(value) {
                        return Err(EditError::DuplicateFieldValue(value));
                    }
                    field.is_optional = false;
                }
            }
            Ok(field)
        })
        .collect()
}

/// Field の DataType。Alias・NodeId はそのまま、Alias の無い組み込み型名は NodeId にする
fn field_data_type(set: &NodeSet, data_type: &str) -> Result<String, EditError> {
    let id = data_type_id(set, data_type)?;
    let data_type = data_type.trim();
    Ok(if set.resolve_node_id(data_type).is_ok() {
        data_type.to_string()
    } else {
        id.to_string()
    })
}

/// 列挙型の EnumStrings / EnumValues プロパティの新しい値（プロパティの位置, 値の XML）
fn enum_property_values(
    set: &NodeSet,
    data_type: &NodeId,
    fields: &[DataTypeField],
) -> Result<Vec<(usize, String)>, EditError> {
    let display_name = |field: &DataTypeField| {
        field
            .display_names
            .first()
            .cloned()
            .unwrap_or_else(|| LocalizedText::new(field.name.clone()))
    };
    let mut values = Vec::new();
    if let Some((index, _)) = find_property(set, data_type, &QualifiedName::new(0, "EnumStrings")) {
        let sequential = fields.iter().enumerate().all(|(position, field)| {
            field.value.and_then(|v| usize::try_from(v).ok()) == Some(position)
        });
        if !sequential {
            return Err(EditError::EnumStringsNeedSequentialValues);
        }
        let strings: Vec<_> = fields.iter().map(display_name).collect();
        values.push((index, enum_strings_xml(&strings)));
    }
    if let Some((index, _)) = find_property(set, data_type, &QualifiedName::new(0, "EnumValues")) {
        let enum_values: Vec<_> = fields
            .iter()
            .map(|field| EnumValue {
                value: field.value.map(i64::from).unwrap_or_default(),
                display_name: display_name(field),
                description: field.descriptions.first().cloned(),
            })
            .collect();
        values.push((index, enum_values_xml(&enum_values)));
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{LocalizedText, UANode};
    use crate::xml::enum_values::{enum_strings_xml, enum_values_xml, EnumValue};

    const XML: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd" xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd">
  <NamespaceUris><Uri>urn:types</Uri></NamespaceUris>
  <Aliases><Alias Alias="Double">i=11</Alias><Alias Alias="HasSubtype">i=45</Alias></Aliases>
  <UADataType NodeId="ns=1;i=1" BrowseName="1:PointType">
    <DisplayName>PointType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:PointType" SymbolicName="Point">
      <Field Name="X" DataType="Double" SymbolicName="x"><Description>Horizontal</Description></Field>
      <Field Name="Y" DataType="Double"/>
    </Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=2" BrowseName="1:Point3DType">
    <DisplayName>Point3DType</DisplayName>
    <References><Reference ReferenceType="i=45" IsForward="false">ns=1;i=1</Reference></References>
  </UADataType>
  <UADataType NodeId="ns=1;i=3" BrowseName="1:ModeEnum">
    <DisplayName>ModeEnum</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference>
      <Reference ReferenceType="HasProperty">ns=1;i=30</Reference>
    </References>
    <Definition Name="1:ModeEnum">
      <Field Name="Auto" Value="0"/>
      <Field Name="Manual" Value="1"/>
    </Definition>
  </UADataType>
  <UAVariable NodeId="ns=1;i=30" BrowseName="EnumStrings" ParentNodeId="ns=1;i=3" DataType="LocalizedText" ValueRank="1" ArrayDimensions="2">
    <DisplayName>EnumStrings</DisplayName>
    <Value><ListOfLocalizedText><LocalizedText><Text>Auto</Text></LocalizedText><LocalizedText><Text>Manual</Text></LocalizedText></ListOfLocalizedText></Value>
  </UAVariable>
  <UADataType NodeId="ns=1;i=4" BrowseName="1:StateEnum">
    <DisplayName>StateEnum</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
    <Definition Name="1:StateEnum"><Field Name="On" Value="1"/></Definition>
  </UADataType>
  <UAVariable NodeId="ns=1;i=40" BrowseName="EnumValues" ParentNodeId="ns=1;i=4" DataType="EnumValueType" ValueRank="1" ArrayDimensions="1">
    <DisplayName>EnumValues</DisplayName>
    <References><Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=4</Reference></References>
  </UAVariable>
  <UADataType NodeId="ns=1;i=5" BrowseName="1:FlagsType">
    <DisplayName>FlagsType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=7</Reference></References>
    <Definition Name="1:FlagsType" IsOptionSet="true"><Field Name="Ready" Value="0"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=6" BrowseName="1:ChoiceType">
    <DisplayName>ChoiceType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=12756</Reference></References>
  </UADataType>
  <UADataType NodeId="ns=1;i=7" BrowseName="1:Handle">
    <DisplayName>Handle</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=7</Reference></References>
  </UADataType>
  <UADataType NodeId="ns=1;i=8" BrowseName="1:Imported">
    <DisplayName>Imported</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=2;i=1</Reference></References>
    <Definition Name="1:Imported"><Field Name="A" Value="5"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=9" BrowseName="1:ImportedStructure">
    <DisplayName>ImportedStructure</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=2;i=1</Reference></References>
    <Definition Name="1:ImportedStructure"><Field Name="A" DataType="Double"/></Definition>
  </UADataType>
  <UAObject NodeId="ns=1;i=100" BrowseName="1:NotAType"><DisplayName>NotAType</DisplayName></UAObject>
</UANodeSet>"#;

    fn set() -> NodeSet {
        crate::xml::read_nodeset(XML).unwrap()
    }

    fn id(raw: &str) -> NodeId {
        raw.parse().unwrap()
    }

    fn definition(set: &NodeSet, raw: &str) -> crate::domain::DataTypeDefinition {
        match set.find_node(&id(raw)) {
            Some(UANode::DataType(data_type)) => data_type.definition.clone().unwrap(),
            other => panic!("{raw} is not a DataType with a definition: {other:?}"),
        }
    }

    fn property_value(set: &NodeSet, raw: &str) -> Option<String> {
        match set.find_node(&id(raw)) {
            Some(UANode::Variable(var)) => var.value.clone(),
            other => panic!("{raw} is not a Variable: {other:?}"),
        }
    }

    fn field(name: &str, data_type: &str) -> DataTypeField {
        let mut field = DataTypeField::new(name);
        field.data_type = data_type.into();
        field
    }

    fn value(name: &str, value: i32) -> DataTypeField {
        let mut field = DataTypeField::new(name);
        field.value = Some(value);
        field
    }

    #[test]
    fn tells_which_data_types_can_have_definitions() {
        let set = set();
        let kind = |raw| definition_kind(&set, &id(raw));
        assert_eq!(kind("ns=1;i=1"), Some(DefinitionKind::Structure));
        assert_eq!(
            kind("ns=1;i=2"),
            Some(DefinitionKind::Structure),
            "via a NodeSet supertype"
        );
        assert_eq!(kind("ns=1;i=3"), Some(DefinitionKind::Enumeration));
        assert_eq!(kind("ns=1;i=5"), Some(DefinitionKind::OptionSet));
        assert_eq!(kind("ns=1;i=6"), Some(DefinitionKind::Union));
        assert_eq!(
            kind("ns=1;i=7"),
            None,
            "a plain UInt32 subtype has no definition"
        );
        // 上位の型が NodeSet に無ければ既存の定義から判定する
        assert_eq!(kind("ns=1;i=8"), Some(DefinitionKind::Enumeration));
        assert_eq!(kind("ns=1;i=9"), Some(DefinitionKind::Structure));
        assert_eq!(kind("ns=1;i=100"), None);
        assert_eq!(kind("ns=1;i=999"), None);
        let json = serde_json::to_value([DefinitionKind::OptionSet]).unwrap();
        assert_eq!(json, serde_json::json!(["optionSet"]));
    }

    #[test]
    fn tells_the_kinds_of_all_nodes_at_once() {
        let mut set = set();
        // 上位の型を親側の順方向参照で記録したもの
        set.nodes.push(
            crate::xml::read_nodeset(
                r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <UADataType NodeId="ns=1;i=50" BrowseName="1:Base">
    <DisplayName>Base</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference>
      <Reference ReferenceType="HasSubtype">ns=1;i=51</Reference>
    </References>
  </UADataType>
</UANodeSet>"#,
            )
            .unwrap()
            .nodes
            .remove(0),
        );
        let mut derived = set.nodes[0].clone();
        derived.base_mut().node_id = id("ns=1;i=51");
        derived.base_mut().references.clear();
        if let UANode::DataType(data_type) = &mut derived {
            data_type.definition = None;
        }
        set.nodes.push(derived);

        let one_by_one: Vec<_> = set
            .nodes
            .iter()
            .map(|node| definition_kind(&set, node.node_id()))
            .collect();
        assert_eq!(definition_kinds(&set), one_by_one);
        assert_eq!(one_by_one.last(), Some(&Some(DefinitionKind::Enumeration)));
    }

    #[test]
    fn replaces_structure_fields_and_keeps_what_is_not_edited() {
        let mut set = set();
        let mut x = definition(&set, "ns=1;i=1").fields[0].clone();
        x.name = " Left ".into();
        x.data_type = "Float".into();
        x.value_rank = 1;
        x.array_dimensions = Some(" 4 ".into());
        x.is_optional = true;
        x.value = Some(3);
        let mut z = field("Z", "Double");
        z.descriptions = vec![LocalizedText::new(" ")];
        update_definition(&mut set, &id("ns=1;i=1"), vec![z, x]).unwrap();

        let updated = definition(&set, "ns=1;i=1");
        assert_eq!(
            updated.symbolic_name.as_deref(),
            Some("Point"),
            "definition attributes stay"
        );
        let [z, left] = updated.fields.as_slice() else {
            panic!("two fields expected: {:?}", updated.fields);
        };
        assert_eq!(z.data_type, "Double", "an alias stays as written");
        assert!(z.descriptions.is_empty(), "blank descriptions are dropped");
        assert_eq!(left.name, "Left");
        assert_eq!(
            left.data_type, "i=10",
            "a built-in name without alias becomes its NodeId"
        );
        assert_eq!(left.array_dimensions.as_deref(), Some("4"));
        assert!(left.is_optional);
        assert_eq!(left.value, None, "structure fields have no value");
        assert_eq!(left.symbolic_name.as_deref(), Some("x"));
        assert_eq!(left.descriptions, [LocalizedText::new("Horizontal")]);
    }

    #[test]
    fn creates_the_definition_of_a_data_type_without_one() {
        let mut set = set();
        update_definition(&mut set, &id("ns=1;i=6"), vec![field("Text", "String")]).unwrap();
        let created = definition(&set, "ns=1;i=6");
        assert_eq!(created.name, "1:ChoiceType");
        assert!(created.is_union && !created.is_option_set);
        assert_eq!(created.fields[0].data_type, "i=12");
        assert!(!created.fields[0].is_optional);

        update_definition(&mut set, &id("ns=1;i=2"), vec![]).unwrap();
        let empty = definition(&set, "ns=1;i=2");
        assert!(empty.fields.is_empty() && !empty.is_union);
    }

    #[test]
    fn updates_enumerations_and_their_enum_strings() {
        let mut set = set();
        let mut off = value(" Off ", 1);
        off.data_type = "Double".into();
        update_definition(&mut set, &id("ns=1;i=3"), vec![value("On", 0), off]).unwrap();
        let fields = definition(&set, "ns=1;i=3").fields;
        assert_eq!(fields[1].name, "Off");
        assert_eq!(
            fields[1].data_type, "Double",
            "enumeration fields keep their other attributes"
        );
        assert_eq!(
            property_value(&set, "ns=1;i=30"),
            Some(enum_strings_xml(&[
                LocalizedText::new("On"),
                LocalizedText::new("Off")
            ]))
        );

        // EnumStrings は 0 から順に並んだ値しか表せない
        let before = set.clone();
        assert_eq!(
            update_definition(&mut set, &id("ns=1;i=3"), vec![value("On", 1)]),
            Err(EditError::EnumStringsNeedSequentialValues)
        );
        assert_eq!(set, before);
    }

    #[test]
    fn updates_enum_values_with_display_names_and_descriptions() {
        let mut set = set();
        let mut on = value("On", 1);
        on.display_names = vec![LocalizedText::new("Switched on")];
        on.descriptions = vec![LocalizedText::new("Running")];
        update_definition(&mut set, &id("ns=1;i=4"), vec![on, value("Off", 4)]).unwrap();
        assert_eq!(
            property_value(&set, "ns=1;i=40"),
            Some(enum_values_xml(&[
                EnumValue {
                    value: 1,
                    display_name: LocalizedText::new("Switched on"),
                    description: Some(LocalizedText::new("Running")),
                },
                EnumValue {
                    value: 4,
                    display_name: LocalizedText::new("Off"),
                    description: None,
                },
            ]))
        );
        match set.find_node(&id("ns=1;i=40")) {
            Some(UANode::Variable(var)) => assert_eq!(var.array_dimensions.as_deref(), Some("2")),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn rejects_invalid_fields() {
        let structure = id("ns=1;i=1");
        let enumeration = id("ns=1;i=4");
        let mut too_low = field("A", "Double");
        too_low.value_rank = -4;
        let mut bad_dimensions = field("A", "Double");
        bad_dimensions.array_dimensions = Some("x".into());
        let cases = [
            (
                &structure,
                vec![field(" ", "Double")],
                EditError::EmptyFieldName,
            ),
            (
                &structure,
                vec![field("A", "Double"), field("A ", "Double")],
                EditError::DuplicateFieldName("A".into()),
            ),
            (&structure, vec![field("A", " ")], EditError::EmptyDataType),
            (
                &structure,
                vec![field("A", "Speedy")],
                EditError::InvalidDataType("Speedy".into()),
            ),
            (&structure, vec![too_low], EditError::InvalidValueRank(-4)),
            (
                &structure,
                vec![bad_dimensions],
                EditError::InvalidArrayDimensions("x".into()),
            ),
            (
                &enumeration,
                vec![DataTypeField::new("A")],
                EditError::MissingFieldValue("A".into()),
            ),
            (
                &enumeration,
                vec![value("A", 1), value("B", 1)],
                EditError::DuplicateFieldValue(1),
            ),
            (
                &id("ns=1;i=100"),
                vec![],
                EditError::NotADataType(id("ns=1;i=100")),
            ),
            (
                &id("ns=1;i=7"),
                vec![],
                EditError::NoDefinition(id("ns=1;i=7")),
            ),
            (
                &id("ns=1;i=999"),
                vec![],
                EditError::NodeNotFound(id("ns=1;i=999")),
            ),
        ];
        for (data_type, fields, expected) in cases {
            let mut set = set();
            let before = set.clone();
            assert_eq!(
                update_definition(&mut set, data_type, fields),
                Err(expected)
            );
            assert_eq!(set, before);
        }
    }
}
