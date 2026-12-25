//! Variable / VariableType の値の種類（どの形で表示・編集できるか）

use serde::Serialize;

use super::instantiate::supertype;
use super::reference_type::same_reference_type;
use super::references::{NamespaceMapping, ReferenceLibrary};
use super::standard_ids::{ns0, HAS_SUBTYPE};
use super::{Identifier, NodeId, NodeSet, QualifiedName, UADataType, UANode, OPC_UA_NAMESPACE_URI};
use crate::xml::typed_value::{
    read_value, EnumChoice, EnumLayout, FieldLayout, Rank, StructureLayout, TypeLayout, Value,
};
use crate::xml::variant::{array_value_items, scalar_value_text, SCALAR_TYPES, TYPES_NAMESPACE};

const HAS_ENCODING: &str = "HasEncoding";
const DEFAULT_XML: &str = "Default XML";
/// 標準の Structure（フィールドを持たない）
const STRUCTURE_ID: u32 = 22;

/// 基本モデルにある、組み込みスカラー型の派生型（基本モデルを参照用に読み込んでいなくても扱う）
pub(super) const SCALAR_SUBTYPES: [(u32, &str); 15] = [
    (288, "UInt32"),   // IntegerId
    (289, "UInt32"),   // Counter
    (290, "Double"),   // Duration
    (291, "String"),   // NumericRange
    (292, "String"),   // Time
    (293, "DateTime"), // Date
    (294, "DateTime"), // UtcTime
    (295, "String"),   // LocaleId
    (12877, "String"), // NormalizedString
    (12878, "String"), // DecimalString
    (12879, "String"), // DurationString
    (12880, "String"), // TimeString
    (12881, "String"), // DateString
    (17588, "UInt32"), // Index
    (20998, "UInt32"), // VersionTime
];

/// 値を表示・編集できる形
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ValueView {
    /// 組み込み型のスカラー値（文字列で入力する）
    Scalar { text: String },
    /// DataType の定義に沿って編集する値（値がまだ無ければ `value` は無い）
    Typed {
        layout: TypeLayout,
        rank: Rank,
        #[serde(skip_serializing_if = "Option::is_none")]
        value: Option<Value>,
    },
}

/// ノードの値を表示・編集できる形（Variable / VariableType 以外や、扱えない値は `None`）。
/// 値がまだ無く、組み込み型のスカラーとして文字列で入力するものも `None`。
/// NodeSet に無い DataType は `library`（参照用 NodeSet）から探す
pub fn value_view(set: &NodeSet, library: &ReferenceLibrary, node: &UANode) -> Option<ValueView> {
    let (data_type, value_rank, value) = match node {
        UANode::Variable(v) => (&v.data_type, v.value_rank, v.value.as_deref()),
        UANode::VariableType(v) => (&v.data_type, v.value_rank, v.value.as_deref()),
        _ => return None,
    };
    let layout = type_layout(set, library, data_type);
    let Some(raw) = value else {
        let layout = layout?;
        let rank = match value_rank {
            0 | 1 => Rank::Array,
            rank if rank >= 2 => Rank::Matrix,
            _ => Rank::Scalar,
        };
        let unsupported = matches!(
            (&layout, rank),
            (TypeLayout::Scalar { .. }, Rank::Scalar) | (TypeLayout::Structure(_), Rank::Matrix)
        );
        return (!unsupported).then_some(ValueView::Typed {
            layout,
            rank,
            value: None,
        });
    };
    if matches!(layout, None | Some(TypeLayout::Scalar { .. })) {
        if let Some(text) = scalar_value_text(raw) {
            return Some(ValueView::Scalar { text });
        }
        if let Some((type_name, items)) = array_value_items(raw) {
            return Some(ValueView::Typed {
                layout: TypeLayout::Scalar { type_name },
                rank: Rank::Array,
                value: Some(Value::Array {
                    items: items
                        .into_iter()
                        .map(|text| Value::Scalar { text })
                        .collect(),
                }),
            });
        }
    }
    let layout = layout?;
    let (rank, value) = read_value(raw, &layout)?;
    Some(ValueView::Typed {
        layout,
        rank,
        value: Some(value),
    })
}

/// DataType（Alias・NodeId 文字列・組み込み型の名前）の値の型。
/// NodeSet に無い DataType は `library` から探す。扱えない型（Union・OptionSet・自分を含む Structure、
/// 多次元配列のフィールド、編集中の NodeSet に無い名前空間の型を使うものなど）は `None`
pub(super) fn type_layout(
    set: &NodeSet,
    library: &ReferenceLibrary,
    data_type: &str,
) -> Option<TypeLayout> {
    match set.resolve_node_id(data_type) {
        Ok(id) => Resolver {
            set,
            library,
            visiting: Vec::new(),
        }
        .layout(&id),
        Err(_) => SCALAR_TYPES
            .iter()
            .find(|(_, name)| *name == data_type)
            .map(|(_, type_name)| TypeLayout::Scalar { type_name }),
    }
}

/// 基本モデルの組み込みスカラー型（とその派生型）なら、その型名
fn built_in(id: &NodeId) -> Option<&'static str> {
    let NodeId {
        namespace_index: 0,
        identifier: Identifier::Numeric(number),
    } = id
    else {
        return None;
    };
    SCALAR_TYPES
        .iter()
        .chain(&SCALAR_SUBTYPES)
        .find(|(scalar, _)| scalar == number)
        .map(|(_, name)| *name)
}

/// DataType を定義している NodeSet（編集中の NodeSet、または参照用 NodeSet と名前空間の対応）
#[derive(Clone, Copy)]
struct Scope<'a> {
    set: &'a NodeSet,
    mapping: Option<NamespaceMapping<'a>>,
}

impl Scope<'_> {
    /// この NodeSet の NodeId を、編集中の NodeSet の NodeId に直す
    fn target_id(&self, id: &NodeId) -> Option<NodeId> {
        match &self.mapping {
            None => Some(id.clone()),
            Some(mapping) => mapping.node_id(id),
        }
    }

    /// この NodeSet での DataType の書き方（Alias・NodeId）を、編集中の NodeSet の NodeId に直す
    fn resolve(&self, data_type: &str) -> Option<NodeId> {
        self.target_id(&self.set.resolve_node_id(data_type).ok()?)
    }

    /// この NodeSet の名前空間番号の URI
    fn uri(&self, index: u16) -> Option<String> {
        match (&self.mapping, index) {
            (Some(mapping), _) => Some(mapping.uri(index)),
            (None, 0) => Some(OPC_UA_NAMESPACE_URI.to_string()),
            (None, _) => self.set.namespace_uris.get(usize::from(index) - 1).cloned(),
        }
    }

    /// 名前空間番号 `index` の型を書く XML 名前空間
    fn xml_namespace(&self, index: u16) -> String {
        self.uri(index).map_or_else(
            || TYPES_NAMESPACE.to_string(),
            |uri| xml_namespace(self.set, &uri),
        )
    }
}

/// 名前空間 `uri` の型を書く XML 名前空間（`set` のモデル表の XmlSchemaUri、無ければ `uri`）
pub(super) fn xml_namespace(set: &NodeSet, uri: &str) -> String {
    if uri == OPC_UA_NAMESPACE_URI {
        return TYPES_NAMESPACE.to_string();
    }
    set.models
        .iter()
        .find(|model| model.model_uri == uri)
        .and_then(|model| model.xml_schema_uri.clone())
        .unwrap_or_else(|| uri.to_string())
}

/// DataType の定義をたどって値の型を作る
struct Resolver<'a> {
    set: &'a NodeSet,
    library: &'a ReferenceLibrary,
    /// たどっている途中の DataType（自分を含む Structure を見つけるため）
    visiting: Vec<NodeId>,
}

impl<'a> Resolver<'a> {
    /// 編集中の NodeSet の NodeId `id` の DataType の値の型。フィールドの無い Structure は扱わない
    fn layout(&mut self, id: &NodeId) -> Option<TypeLayout> {
        self.any_layout(id)
            .filter(|layout| !matches!(layout, TypeLayout::Structure(s) if s.fields.is_empty()))
    }

    /// [`Self::layout`] と同じ。フィールドの無い Structure（派生型の上位になる）も返す
    fn any_layout(&mut self, id: &NodeId) -> Option<TypeLayout> {
        if let Some(type_name) = built_in(id) {
            return Some(TypeLayout::Scalar { type_name });
        }
        if self.visiting.contains(id) {
            return None;
        }
        let (scope, data_type) = self.find(id)?;
        self.visiting.push(id.clone());
        let layout = self.layout_of(scope, data_type, id);
        self.visiting.pop();
        layout
    }

    /// DataType を、編集中の NodeSet から、無ければ参照用 NodeSet から探す
    fn find(&self, id: &NodeId) -> Option<(Scope<'a>, &'a UADataType)> {
        let (scope, node) = match self.set.find_node(id) {
            Some(node) => (
                Scope {
                    set: self.set,
                    mapping: None,
                },
                node,
            ),
            None => {
                let (_, mapping, node) = self.library.find(&self.set.namespace_uris, id)?;
                (
                    Scope {
                        set: mapping.from,
                        mapping: Some(mapping),
                    },
                    node,
                )
            }
        };
        match node {
            UANode::DataType(data_type) => Some((scope, data_type)),
            _ => None,
        }
    }

    fn layout_of(
        &mut self,
        scope: Scope<'a>,
        data_type: &'a UADataType,
        id: &NodeId,
    ) -> Option<TypeLayout> {
        let parent = parent_type(scope.set, data_type);
        let Some(definition) = data_type.definition.as_ref() else {
            // 定義の無い DataType は、上位の型（組み込み型・列挙型）の派生型として扱う
            return self
                .any_layout(&scope.target_id(&parent?)?)
                .filter(|layout| !matches!(layout, TypeLayout::Structure(_)));
        };
        let adds_fields = !definition.fields.is_empty();
        if definition.is_union || (definition.is_option_set && adds_fields) {
            return None;
        }
        let name = QualifiedName::parse(&definition.name).map_or_else(
            |_| data_type.base.browse_name.name.clone(),
            |name| name.name,
        );
        let namespace = scope.xml_namespace(data_type.base.node_id.namespace_index);
        if definition.fields.iter().any(|field| field.value.is_some()) {
            let choices = definition
                .fields
                .iter()
                .map(|field| {
                    Some(EnumChoice {
                        name: field.name.clone(),
                        value: field.value?,
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            return Some(TypeLayout::Enum(EnumLayout {
                name,
                namespace,
                choices,
            }));
        }
        // 上位の Structure のフィールドが先に来る。上位の型の形が分からなければ、
        // フィールドの足りない値を書かないように扱わない
        let mut fields = match parent.filter(|parent| *parent != ns0(STRUCTURE_ID)) {
            None => Vec::new(),
            Some(parent) => match self.any_layout(&scope.target_id(&parent)?)? {
                TypeLayout::Structure(parent) => inherited_fields(parent, &namespace),
                _ if adds_fields => return None,
                // フィールドを加えない、組み込み型・列挙型の派生型
                layout => return Some(layout),
            },
        };
        let own = definition
            .fields
            .iter()
            .map(|field| {
                let is_array = match field.value_rank {
                    -1 => false,
                    1 => true,
                    _ => return None,
                };
                Some(FieldLayout {
                    name: field.name.clone(),
                    optional: field.is_optional,
                    is_array,
                    namespace: None,
                    layout: self.layout(&scope.resolve(&field.data_type)?)?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        fields.extend(own);
        let type_id = xml_encoding(scope.set, data_type)
            .and_then(|encoding| scope.target_id(&encoding))
            .unwrap_or_else(|| id.clone());
        Some(TypeLayout::Structure(StructureLayout {
            type_id: type_id.to_string(),
            name,
            namespace,
            fields,
        }))
    }
}

/// 上位の Structure から、XML 名前空間が `namespace` の派生型に継承するフィールド。
/// 名前空間が違えば、フィールドの要素は上位の Structure の名前空間に書く
fn inherited_fields(parent: StructureLayout, namespace: &str) -> Vec<FieldLayout> {
    let parent_namespace = parent.namespace;
    parent
        .fields
        .into_iter()
        .map(|field| {
            let written = field.namespace.unwrap_or_else(|| parent_namespace.clone());
            FieldLayout {
                namespace: Some(written).filter(|written| written != namespace),
                ..field
            }
        })
        .collect()
}

/// DataType の直接の上位の型（`set` の NodeId）
fn parent_type(set: &NodeSet, data_type: &UADataType) -> Option<NodeId> {
    let recorded = data_type
        .base
        .references
        .iter()
        .find(|r| !r.is_forward && same_reference_type(set, &r.reference_type, HAS_SUBTYPE));
    // 上位の型の側に記録された参照は NodeSet 全体から探すので、後にする
    recorded
        .map(|r| r.target.clone())
        .or_else(|| supertype(set, &data_type.base.node_id))
}

/// DataType の XML エンコーディング（HasEncoding で結ばれた `Default XML`）
fn xml_encoding(set: &NodeSet, data_type: &UADataType) -> Option<NodeId> {
    let id = &data_type.base.node_id;
    let is_default_xml = |node_id: &NodeId| {
        set.find_node(node_id)
            .is_some_and(|n| n.base().browse_name.name == DEFAULT_XML)
    };
    let forward = data_type.base.references.iter().find(|r| {
        r.is_forward
            && same_reference_type(set, &r.reference_type, HAS_ENCODING)
            && is_default_xml(&r.target)
    });
    if let Some(reference) = forward {
        return Some(reference.target.clone());
    }
    set.nodes
        .iter()
        .find(|node| {
            node.base().browse_name.name == DEFAULT_XML
                && node.base().references.iter().any(|r| {
                    !r.is_forward
                        && &r.target == id
                        && same_reference_type(set, &r.reference_type, HAS_ENCODING)
                })
        })
        .map(|node| node.node_id().clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{NodeId, ReferenceNodeSet};
    use crate::xml::read_nodeset;
    use crate::xml::typed_value::{EnumChoice, EnumLayout, FieldLayout, StructureLayout};

    const MODEL: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri><Uri>urn:di</Uri></NamespaceUris>
  <Models><Model ModelUri="urn:boiler" XmlSchemaUri="urn:boiler:types"/></Models>
  <Aliases><Alias Alias="Double">i=11</Alias><Alias Alias="Setpoint">ns=1;i=3001</Alias></Aliases>
  <UADataType NodeId="ns=1;i=3001" BrowseName="1:Setpoint">
    <DisplayName>Setpoint</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference>
      <Reference ReferenceType="HasEncoding">ns=1;i=3003</Reference>
      <Reference ReferenceType="HasEncoding">ns=1;i=3002</Reference>
    </References>
    <Definition Name="1:Setpoint">
      <Field Name="Target" DataType="Double"/>
      <Field Name="Label" DataType="i=12"/>
      <Field Name="Steps" DataType="i=6" ValueRank="1"/>
    </Definition>
  </UADataType>
  <UAObject NodeId="ns=1;i=3002" BrowseName="Default XML"><DisplayName>Default XML</DisplayName></UAObject>
  <UAObject NodeId="ns=1;i=3003" BrowseName="Default Binary"><DisplayName>Default Binary</DisplayName></UAObject>
  <UADataType NodeId="ns=1;i=3010" BrowseName="1:Plain">
    <DisplayName>Plain</DisplayName>
    <Definition Name="1:Plain"><Field Name="On" DataType="i=1"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3020" BrowseName="1:WithOptional">
    <DisplayName>WithOptional</DisplayName>
    <Definition Name="1:WithOptional">
      <Field Name="A" DataType="i=6" IsOptional="true"/>
      <Field Name="Mode" DataType="ns=1;i=3024"/>
      <Field Name="Inner" DataType="ns=1;i=3010" ValueRank="1"/>
      <Field Name="Period" DataType="i=290"/>
      <Field Name="Label" DataType="ns=1;i=3027"/>
    </Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3021" BrowseName="1:Choice">
    <DisplayName>Choice</DisplayName>
    <Definition Name="1:Choice" IsUnion="true"><Field Name="A" DataType="i=6"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3023" BrowseName="1:Matrix">
    <DisplayName>Matrix</DisplayName>
    <Definition Name="1:Matrix"><Field Name="Cells" DataType="i=6" ValueRank="2"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3024" BrowseName="1:Mode">
    <DisplayName>Mode</DisplayName>
    <Definition Name="1:Mode"><Field Name="Manual" Value="0"/><Field Name="Auto" Value="1"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3025" BrowseName="1:Loop">
    <DisplayName>Loop</DisplayName>
    <Definition Name="1:Loop"><Field Name="Next" DataType="ns=1;i=3025" IsOptional="true"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3026" BrowseName="1:Flags">
    <DisplayName>Flags</DisplayName>
    <Definition Name="1:Flags" IsOptionSet="true"><Field Name="A" Value="0"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3027" BrowseName="1:Name">
    <DisplayName>Name</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=12</Reference></References>
  </UADataType>
  <UADataType NodeId="ns=1;i=3028" BrowseName="1:Abstract">
    <DisplayName>Abstract</DisplayName>
  </UADataType>
  <UAObjectType NodeId="ns=1;i=3030" BrowseName="1:NotADataType"><DisplayName>NotADataType</DisplayName></UAObjectType>
</UANodeSet>"#;

    /// 参照用に読み込む DI（編集中の NodeSet では ns=2、DI の中では ns=1）
    const DI: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:di</Uri></NamespaceUris>
  <Models><Model ModelUri="urn:di" XmlSchemaUri="urn:di:types"/></Models>
  <Aliases><Alias Alias="Level">ns=1;i=6002</Alias></Aliases>
  <UADataType NodeId="ns=1;i=6001" BrowseName="1:Address">
    <DisplayName>Address</DisplayName>
    <References><Reference ReferenceType="HasEncoding">ns=1;i=6003</Reference></References>
    <Definition Name="1:Address"><Field Name="Street" DataType="i=12"/><Field Name="Level" DataType="Level"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=6002" BrowseName="1:Level">
    <DisplayName>Level</DisplayName>
    <Definition Name="1:Level"><Field Name="Low" Value="1"/></Definition>
  </UADataType>
  <UAObject NodeId="ns=1;i=6003" BrowseName="Default XML"><DisplayName>Default XML</DisplayName></UAObject>
  <UADataType NodeId="ns=1;i=6004" BrowseName="1:Elsewhere">
    <DisplayName>Elsewhere</DisplayName>
    <Definition Name="1:Elsewhere"><Field Name="X" DataType="ns=2;i=1"/></Definition>
  </UADataType>
</UANodeSet>"#;

    fn model() -> NodeSet {
        read_nodeset(MODEL).unwrap()
    }

    fn di() -> ReferenceLibrary {
        let mut library = ReferenceLibrary::default();
        library.add(ReferenceNodeSet {
            name: "di.xml".into(),
            path: "/di.xml".into(),
            set: read_nodeset(DI).unwrap(),
        });
        library
    }

    fn layout(set: &NodeSet, data_type: &str) -> Option<TypeLayout> {
        type_layout(set, &ReferenceLibrary::default(), data_type)
    }

    fn variable(data_type: &str, value_rank: i32, value: Option<&str>) -> UANode {
        let mut set = read_nodeset(&format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <UAVariable NodeId="ns=1;i=1" BrowseName="1:V" DataType="{data_type}" ValueRank="{value_rank}"><DisplayName>V</DisplayName></UAVariable>
</UANodeSet>"#
        ))
        .unwrap();
        let mut node = set.nodes.remove(0);
        if let UANode::Variable(v) = &mut node {
            v.value = value.map(String::from);
        }
        node
    }

    fn view(set: &NodeSet, node: &UANode) -> Option<ValueView> {
        value_view(set, &ReferenceLibrary::default(), node)
    }

    fn scalar(type_name: &'static str) -> TypeLayout {
        TypeLayout::Scalar { type_name }
    }

    fn field(name: &str, layout: TypeLayout) -> FieldLayout {
        FieldLayout {
            name: name.into(),
            optional: false,
            is_array: false,
            namespace: None,
            layout,
        }
    }

    fn setpoint() -> TypeLayout {
        TypeLayout::Structure(StructureLayout {
            type_id: "ns=1;i=3002".into(),
            name: "Setpoint".into(),
            namespace: "urn:boiler:types".into(),
            fields: vec![
                field("Target", scalar("Double")),
                field("Label", scalar("String")),
                FieldLayout {
                    is_array: true,
                    ..field("Steps", scalar("Int32"))
                },
            ],
        })
    }

    fn mode() -> TypeLayout {
        TypeLayout::Enum(EnumLayout {
            name: "Mode".into(),
            namespace: "urn:boiler:types".into(),
            choices: vec![
                EnumChoice {
                    name: "Manual".into(),
                    value: 0,
                },
                EnumChoice {
                    name: "Auto".into(),
                    value: 1,
                },
            ],
        })
    }

    fn text(text: &str) -> Value {
        Value::Scalar { text: text.into() }
    }

    #[test]
    fn lays_out_structures_from_their_definition() {
        let set = model();
        assert_eq!(layout(&set, "Setpoint"), Some(setpoint()));
        // XML エンコーディングが無ければ DataType の NodeId を書く
        let Some(TypeLayout::Structure(plain)) = layout(&set, "ns=1;i=3010") else {
            panic!("Plain is a structure");
        };
        assert_eq!(plain.type_id, "ns=1;i=3010");
    }

    #[test]
    fn lays_out_enums_optional_fields_nested_structures_and_subtypes_of_built_in_types() {
        let set = model();
        assert_eq!(layout(&set, "ns=1;i=3024"), Some(mode()));
        let Some(TypeLayout::Structure(structure)) = layout(&set, "ns=1;i=3020") else {
            panic!("WithOptional is a structure");
        };
        let plain = layout(&set, "ns=1;i=3010").unwrap();
        assert_eq!(
            structure.fields,
            vec![
                FieldLayout {
                    optional: true,
                    ..field("A", scalar("Int32"))
                },
                field("Mode", mode()),
                FieldLayout {
                    is_array: true,
                    ..field("Inner", plain)
                },
                // Duration（i=290）は Double、String の派生型は String として扱う
                field("Period", scalar("Double")),
                field("Label", scalar("String")),
            ]
        );
        assert_eq!(layout(&set, "Double"), Some(scalar("Double")));
        assert_eq!(layout(&set, "i=294"), Some(scalar("DateTime")));
    }

    #[test]
    fn finds_the_xml_encoding_from_either_side() {
        let mut set = model();
        // DataType からの参照を外し、エンコーディングの側から逆方向に結ぶ
        set.nodes[0]
            .base_mut()
            .references
            .retain(|r| r.reference_type != "HasEncoding");
        set.nodes[1]
            .base_mut()
            .references
            .push(crate::domain::Reference {
                reference_type: "HasEncoding".into(),
                is_forward: false,
                target: NodeId::numeric(1, 3001),
            });
        assert_eq!(layout(&set, "Setpoint"), Some(setpoint()));
    }

    #[test]
    fn writes_into_the_namespace_uri_without_a_schema_uri() {
        let mut set = model();
        set.models.clear();
        let Some(TypeLayout::Structure(structure)) = layout(&set, "Setpoint") else {
            panic!("Setpoint is a structure");
        };
        assert_eq!(structure.namespace, "urn:boiler");
    }

    #[test]
    fn does_not_lay_out_what_it_cannot_edit() {
        let set = model();
        for data_type in [
            "ns=1;i=3021",
            "ns=1;i=3023",
            "ns=1;i=3025",
            "ns=1;i=3026",
            "ns=1;i=3028",
            "ns=1;i=3030",
            "ns=1;i=9999",
            "i=14",
            "Unknown",
        ] {
            assert_eq!(layout(&set, data_type), None, "{data_type}");
        }
    }

    #[test]
    fn uses_types_from_reference_nodesets() {
        let set = model();
        let library = di();
        assert_eq!(
            type_layout(&set, &library, "ns=2;i=6001"),
            Some(TypeLayout::Structure(StructureLayout {
                type_id: "ns=2;i=6003".into(),
                name: "Address".into(),
                namespace: "urn:di:types".into(),
                fields: vec![
                    field("Street", scalar("String")),
                    field(
                        "Level",
                        TypeLayout::Enum(EnumLayout {
                            name: "Level".into(),
                            namespace: "urn:di:types".into(),
                            choices: vec![EnumChoice {
                                name: "Low".into(),
                                value: 1,
                            }],
                        })
                    ),
                ],
            }))
        );
        // 編集中の NodeSet に無い名前空間の型を使うものは扱わない
        assert_eq!(type_layout(&set, &library, "ns=2;i=6004"), None);
        assert_eq!(layout(&set, "ns=2;i=6001"), None);
    }

    #[test]
    fn views_scalars_arrays_and_matrices() {
        let set = model();
        assert_eq!(
            view(&set, &variable("Double", -1, Some("<Double>1.5</Double>"))),
            Some(ValueView::Scalar { text: "1.5".into() })
        );
        assert_eq!(
            view(
                &set,
                &variable(
                    "i=6",
                    1,
                    Some("<ListOfInt32><Int32>1</Int32><Int32>2</Int32></ListOfInt32>")
                )
            ),
            Some(ValueView::Typed {
                layout: scalar("Int32"),
                rank: Rank::Array,
                value: Some(Value::Array {
                    items: vec![text("1"), text("2")]
                }),
            })
        );
        let matrix = "<Matrix><Dimensions><Int32>1</Int32><Int32>2</Int32></Dimensions>\
                      <Elements><Double>1</Double><Double>2</Double></Elements></Matrix>";
        assert_eq!(
            view(&set, &variable("Double", 2, Some(matrix))),
            Some(ValueView::Typed {
                layout: scalar("Double"),
                rank: Rank::Matrix,
                value: Some(Value::Matrix {
                    dimensions: vec![1, 2],
                    items: vec![text("1"), text("2")]
                }),
            })
        );
        // 値がまだ無ければ、ValueRank の次元の空の値から入力する（スカラーは文字列の入力欄）
        let empty = |rank| {
            Some(ValueView::Typed {
                layout: scalar("Double"),
                rank,
                value: None,
            })
        };
        assert_eq!(view(&set, &variable("Double", 0, None)), empty(Rank::Array));
        assert_eq!(view(&set, &variable("Double", 1, None)), empty(Rank::Array));
        assert_eq!(
            view(&set, &variable("Double", 3, None)),
            empty(Rank::Matrix)
        );
        assert_eq!(view(&set, &variable("Double", -1, None)), None);
        // 扱えない型の値
        assert_eq!(
            view(
                &set,
                &variable("i=14", -1, Some("<Guid><String>x</String></Guid>"))
            ),
            None
        );
        assert_eq!(view(&set, &variable("i=14", 1, None)), None);
    }

    #[test]
    fn views_enums_and_structures() {
        let set = model();
        assert_eq!(
            view(&set, &variable("ns=1;i=3024", -1, Some("<Int32>1</Int32>"))),
            Some(ValueView::Typed {
                layout: mode(),
                rank: Rank::Scalar,
                value: Some(text("1")),
            })
        );
        assert_eq!(
            view(&set, &variable("ns=1;i=3024", -1, None)),
            Some(ValueView::Typed {
                layout: mode(),
                rank: Rank::Scalar,
                value: None,
            })
        );
        let written = r#"<ExtensionObject><TypeId><Identifier>ns=1;i=3002</Identifier></TypeId><Body><Setpoint><Target>21.5</Target></Setpoint></Body></ExtensionObject>"#;
        assert_eq!(
            view(&set, &variable("Setpoint", -1, Some(written))),
            Some(ValueView::Typed {
                layout: setpoint(),
                rank: Rank::Scalar,
                value: Some(Value::Structure {
                    fields: vec![
                        Some(text("21.5")),
                        Some(text("")),
                        Some(Value::Array { items: vec![] }),
                    ]
                }),
            })
        );
        assert_eq!(
            view(&set, &variable("Setpoint", 1, None)),
            Some(ValueView::Typed {
                layout: setpoint(),
                rank: Rank::Array,
                value: None,
            })
        );
        // Structure の多次元配列や、読めない値は扱わない
        assert_eq!(view(&set, &variable("Setpoint", 2, None)), None);
        assert_eq!(
            view(
                &set,
                &variable(
                    "Setpoint",
                    -1,
                    Some("<ExtensionObject><Body/></ExtensionObject>")
                )
            ),
            None
        );
        // 参照用 NodeSet の Structure
        let address = "<ExtensionObject><TypeId><Identifier>ns=2;i=6003</Identifier></TypeId>\
                       <Body><Address><Street>Main</Street><Level>Low_1</Level></Address></Body>\
                       </ExtensionObject>";
        let Some(ValueView::Typed { value, .. }) =
            value_view(&set, &di(), &variable("ns=2;i=6001", -1, Some(address)))
        else {
            panic!("Address is a structure");
        };
        assert_eq!(
            value,
            Some(Value::Structure {
                fields: vec![Some(text("Main")), Some(text("1"))]
            })
        );
    }

    #[test]
    fn views_only_variables() {
        let set = model();
        let data_type = set.find_node(&NodeId::numeric(1, 3001)).unwrap();
        assert_eq!(view(&set, data_type), None);
    }

    #[test]
    fn serializes_for_the_frontend() {
        let typed = ValueView::Typed {
            layout: scalar("Double"),
            rank: Rank::Array,
            value: None,
        };
        assert_eq!(
            serde_json::to_value(typed).unwrap(),
            serde_json::json!({
                "kind": "typed",
                "layout": { "kind": "scalar", "typeName": "Double" },
                "rank": "array",
            })
        );
        assert_eq!(
            serde_json::to_value(ValueView::Scalar { text: "1".into() }).unwrap(),
            serde_json::json!({ "kind": "scalar", "text": "1" })
        );
    }

    /// Base（NodeSet 内）─ Middle（フィールドを加えない）─ Derived、DI の Address ─ Home、
    /// 上位の型が見つからない Orphan、上位の型が循環する LoopA・LoopB、フィールドの無い Empty ─ Filled
    const DERIVED: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri><Uri>urn:di</Uri></NamespaceUris>
  <UADataType NodeId="ns=1;i=1" BrowseName="1:Base">
    <DisplayName>Base</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference>
      <Reference ReferenceType="HasSubtype">ns=1;i=2</Reference>
    </References>
    <Definition Name="1:Base"><Field Name="Id" DataType="i=7"/><Field Name="Note" DataType="i=12" IsOptional="true"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=2" BrowseName="1:Middle">
    <DisplayName>Middle</DisplayName>
    <Definition Name="1:Middle"/>
  </UADataType>
  <UADataType NodeId="ns=1;i=3" BrowseName="1:Derived">
    <DisplayName>Derived</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=2</Reference></References>
    <Definition Name="1:Derived"><Field Name="Speed" DataType="i=11"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=4" BrowseName="1:Home">
    <DisplayName>Home</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=2;i=6001</Reference></References>
    <Definition Name="1:Home"><Field Name="Room" DataType="i=12"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=5" BrowseName="1:Orphan">
    <DisplayName>Orphan</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=99</Reference></References>
    <Definition Name="1:Orphan"><Field Name="A" DataType="i=1"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=6" BrowseName="1:LoopA">
    <DisplayName>LoopA</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=7</Reference></References>
    <Definition Name="1:LoopA"><Field Name="A" DataType="i=1"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=7" BrowseName="1:LoopB">
    <DisplayName>LoopB</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=6</Reference></References>
    <Definition Name="1:LoopB"><Field Name="B" DataType="i=1"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=8" BrowseName="1:Empty">
    <DisplayName>Empty</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:Empty"/>
  </UADataType>
  <UADataType NodeId="ns=1;i=9" BrowseName="1:Filled">
    <DisplayName>Filled</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=8</Reference></References>
    <Definition Name="1:Filled"><Field Name="A" DataType="i=1"/></Definition>
  </UADataType>
</UANodeSet>"#;

    fn field_names(layout: Option<TypeLayout>) -> Vec<String> {
        match layout {
            Some(TypeLayout::Structure(structure)) => {
                structure.fields.into_iter().map(|f| f.name).collect()
            }
            other => panic!("expected a structure, got {other:?}"),
        }
    }

    #[test]
    fn puts_the_fields_of_the_parent_structures_first() {
        let set = read_nodeset(DERIVED).unwrap();
        assert_eq!(field_names(layout(&set, "ns=1;i=2")), ["Id", "Note"]);
        assert_eq!(
            field_names(layout(&set, "ns=1;i=3")),
            ["Id", "Note", "Speed"]
        );
        assert_eq!(field_names(layout(&set, "ns=1;i=9")), ["A"]);
        assert_eq!(
            field_names(type_layout(&set, &di(), "ns=2;i=6001")),
            ["Street", "Level"]
        );
        assert_eq!(
            field_names(type_layout(&set, &di(), "ns=1;i=4")),
            ["Street", "Level", "Room"]
        );
    }

    #[test]
    fn does_not_lay_out_structures_with_unknown_inherited_fields() {
        let set = read_nodeset(DERIVED).unwrap();
        for data_type in ["ns=1;i=4", "ns=1;i=5", "ns=1;i=6", "ns=1;i=7", "ns=1;i=8"] {
            assert_eq!(layout(&set, data_type), None, "{data_type}");
        }
    }

    #[test]
    fn writes_inherited_fields_in_the_namespace_of_the_parent_structure() {
        let set = read_nodeset(DERIVED).unwrap();
        let layout = type_layout(&set, &di(), "ns=1;i=4").unwrap();
        let value = Value::Structure {
            fields: vec![Some(text("Main")), Some(text("1")), Some(text("Kitchen"))],
        };
        let written = crate::xml::typed_value::write_value(&layout, &value).unwrap();
        assert!(
            written.contains(
                r#"<Home xmlns="urn:boiler"><Street xmlns="urn:di:types">Main</Street><Level xmlns="urn:di:types">Low_1</Level><Room>Kitchen</Room></Home>"#
            ),
            "{written}"
        );
        assert_eq!(read_value(&written, &layout), Some((Rank::Scalar, value)));
    }
}
