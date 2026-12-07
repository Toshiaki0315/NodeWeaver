//! Variable / VariableType の値の種類（どの形で表示・編集できるか）

use serde::Serialize;

use super::editor::same_reference_type;
use super::{Identifier, NodeId, NodeSet, QualifiedName, UADataType, UANode};
use crate::xml::structure::{structure_fields, FieldLayout, FieldValue, StructureLayout};
use crate::xml::variant::{array_value_items, scalar_value_text, SCALAR_TYPES, TYPES_NAMESPACE};

const HAS_ENCODING: &str = "HasEncoding";
const DEFAULT_XML: &str = "Default XML";

/// 値を表示・編集できる形
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ValueView {
    /// 組み込み型のスカラー値
    Scalar { text: String },
    /// 組み込み型の 1 次元配列（値がまだ無ければ `items` は無い）
    Array {
        type_name: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        items: Option<Vec<String>>,
    },
    /// フィールドが組み込み型の Structure（値がまだ無ければ `values` は無い）
    Structure {
        fields: Vec<FieldLayout>,
        #[serde(skip_serializing_if = "Option::is_none")]
        values: Option<Vec<FieldValue>>,
    },
}

/// ノードの値を表示・編集できる形（Variable / VariableType 以外や、扱えない値は `None`）。
/// 値がまだ無く、スカラーとして入力するものも `None`
pub fn value_view(set: &NodeSet, node: &UANode) -> Option<ValueView> {
    let (data_type, value_rank, value) = match node {
        UANode::Variable(v) => (&v.data_type, v.value_rank, v.value.as_deref()),
        UANode::VariableType(v) => (&v.data_type, v.value_rank, v.value.as_deref()),
        _ => return None,
    };
    let structure = || {
        (super::editor::MIN_VALUE_RANK..=-1)
            .contains(&value_rank)
            .then(|| structure_layout(set, data_type))
            .flatten()
    };
    match value {
        Some(raw) => {
            if let Some(text) = scalar_value_text(raw) {
                return Some(ValueView::Scalar { text });
            }
            if let Some((type_name, items)) = array_value_items(raw) {
                return Some(ValueView::Array {
                    type_name,
                    items: Some(items),
                });
            }
            let layout = structure()?;
            let values = structure_fields(raw, &layout)?;
            Some(ValueView::Structure {
                fields: layout.fields,
                values: Some(values),
            })
        }
        None => {
            if matches!(value_rank, 0 | 1) {
                return scalar_type_name(set, data_type).map(|type_name| ValueView::Array {
                    type_name,
                    items: None,
                });
            }
            structure().map(|layout| ValueView::Structure {
                fields: layout.fields,
                values: None,
            })
        }
    }
}

/// DataType（Alias・NodeId 文字列・型名）が組み込みスカラー型なら、その型名
pub(super) fn scalar_type_name(set: &NodeSet, data_type: &str) -> Option<&'static str> {
    match set.resolve_node_id(data_type) {
        Ok(NodeId {
            namespace_index: 0,
            identifier: Identifier::Numeric(id),
        }) => SCALAR_TYPES
            .iter()
            .find(|(scalar_id, _)| *scalar_id == id)
            .map(|(_, name)| *name),
        Ok(_) => None,
        Err(_) => SCALAR_TYPES
            .iter()
            .find(|(_, name)| *name == data_type)
            .map(|(_, name)| *name),
    }
}

/// DataType が、フィールドがすべて組み込み型（またはその 1 次元配列）の Structure なら、その値の書き方。
/// 省略できるフィールド・Union・列挙型・入れ子の Structure・多次元配列は扱わない
pub(super) fn structure_layout(set: &NodeSet, data_type: &str) -> Option<StructureLayout> {
    let id = set.resolve_node_id(data_type).ok()?;
    let UANode::DataType(node) = set.find_node(&id)? else {
        return None;
    };
    let definition = node.definition.as_ref()?;
    if definition.is_union || definition.is_option_set || definition.fields.is_empty() {
        return None;
    }
    let fields = definition
        .fields
        .iter()
        .map(|field| {
            if field.is_optional || field.value.is_some() {
                return None;
            }
            let is_array = match field.value_rank {
                -1 => false,
                1 => true,
                _ => return None,
            };
            Some(FieldLayout {
                name: field.name.clone(),
                type_name: scalar_type_name(set, &field.data_type)?,
                is_array,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let element = QualifiedName::parse(&definition.name)
        .map_or_else(|_| node.base.browse_name.name.clone(), |name| name.name);
    Some(StructureLayout {
        type_id: xml_encoding(set, node).unwrap_or(id.clone()).to_string(),
        element,
        namespace: xml_namespace(set, id.namespace_index),
        fields,
    })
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

/// 名前空間の Structure を書く XML 名前空間（モデル表の XmlSchemaUri、無ければ名前空間 URI）
fn xml_namespace(set: &NodeSet, namespace_index: u16) -> String {
    let Some(uri) = namespace_index
        .checked_sub(1)
        .and_then(|i| set.namespace_uris.get(usize::from(i)))
    else {
        return TYPES_NAMESPACE.to_string();
    };
    set.models
        .iter()
        .find(|model| &model.model_uri == uri)
        .and_then(|model| model.xml_schema_uri.clone())
        .unwrap_or_else(|| uri.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::NodeId;
    use crate::xml::read_nodeset;

    const MODEL: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri></NamespaceUris>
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
    <Definition Name="1:WithOptional"><Field Name="A" DataType="i=6" IsOptional="true"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3021" BrowseName="1:Choice">
    <DisplayName>Choice</DisplayName>
    <Definition Name="1:Choice" IsUnion="true"><Field Name="A" DataType="i=6"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3022" BrowseName="1:Nested">
    <DisplayName>Nested</DisplayName>
    <Definition Name="1:Nested"><Field Name="Inner" DataType="ns=1;i=3001"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3023" BrowseName="1:Matrix">
    <DisplayName>Matrix</DisplayName>
    <Definition Name="1:Matrix"><Field Name="Cells" DataType="i=6" ValueRank="2"/></Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3024" BrowseName="1:Mode">
    <DisplayName>Mode</DisplayName>
    <Definition Name="1:Mode"><Field Name="Auto" Value="1"/></Definition>
  </UADataType>
  <UAObjectType NodeId="ns=1;i=3030" BrowseName="1:NotADataType"><DisplayName>NotADataType</DisplayName></UAObjectType>
</UANodeSet>"#;

    fn model() -> NodeSet {
        read_nodeset(MODEL).unwrap()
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

    fn setpoint_fields() -> Vec<FieldLayout> {
        vec![
            FieldLayout {
                name: "Target".into(),
                type_name: "Double",
                is_array: false,
            },
            FieldLayout {
                name: "Label".into(),
                type_name: "String",
                is_array: false,
            },
            FieldLayout {
                name: "Steps".into(),
                type_name: "Int32",
                is_array: true,
            },
        ]
    }

    #[test]
    fn lays_out_structures_from_their_definition() {
        let set = model();
        assert_eq!(
            structure_layout(&set, "Setpoint"),
            Some(StructureLayout {
                type_id: "ns=1;i=3002".into(),
                element: "Setpoint".into(),
                namespace: "urn:boiler:types".into(),
                fields: setpoint_fields(),
            })
        );
        // XML エンコーディングが無ければ DataType の NodeId を書く
        let plain = structure_layout(&set, "ns=1;i=3010").unwrap();
        assert_eq!(plain.type_id, "ns=1;i=3010");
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
        assert_eq!(
            structure_layout(&set, "Setpoint").unwrap().type_id,
            "ns=1;i=3002"
        );
    }

    #[test]
    fn writes_into_the_namespace_uri_without_a_schema_uri() {
        let mut set = model();
        set.models.clear();
        assert_eq!(
            structure_layout(&set, "Setpoint").unwrap().namespace,
            "urn:boiler"
        );
    }

    #[test]
    fn does_not_lay_out_what_it_cannot_edit() {
        let set = model();
        for data_type in [
            "ns=1;i=3020",
            "ns=1;i=3021",
            "ns=1;i=3022",
            "ns=1;i=3023",
            "ns=1;i=3024",
            "ns=1;i=3030",
            "ns=1;i=9999",
            "Double",
            "Unknown",
        ] {
            assert_eq!(structure_layout(&set, data_type), None, "{data_type}");
        }
    }

    #[test]
    fn views_scalars_and_arrays() {
        let set = model();
        assert_eq!(
            value_view(&set, &variable("Double", -1, Some("<Double>1.5</Double>"))),
            Some(ValueView::Scalar { text: "1.5".into() })
        );
        assert_eq!(
            value_view(
                &set,
                &variable(
                    "i=6",
                    1,
                    Some("<ListOfInt32><Int32>1</Int32><Int32>2</Int32></ListOfInt32>")
                )
            ),
            Some(ValueView::Array {
                type_name: "Int32",
                items: Some(vec!["1".into(), "2".into()]),
            })
        );
        // 1 次元配列の DataType で値がまだ無ければ、空の配列から入力する
        for value_rank in [0, 1] {
            assert_eq!(
                value_view(&set, &variable("Double", value_rank, None)),
                Some(ValueView::Array {
                    type_name: "Double",
                    items: None,
                })
            );
        }
        // スカラーとして入力するもの・多次元配列・扱えない値
        assert_eq!(value_view(&set, &variable("Double", -1, None)), None);
        assert_eq!(value_view(&set, &variable("Double", 2, None)), None);
        assert_eq!(
            value_view(
                &set,
                &variable("i=14", -1, Some("<Guid><String>x</String></Guid>"))
            ),
            None
        );
    }

    #[test]
    fn views_structures() {
        let set = model();
        assert_eq!(
            value_view(&set, &variable("Setpoint", -1, None)),
            Some(ValueView::Structure {
                fields: setpoint_fields(),
                values: None,
            })
        );
        let written = r#"<ExtensionObject><TypeId><Identifier>ns=1;i=3002</Identifier></TypeId><Body><Setpoint><Target>21.5</Target></Setpoint></Body></ExtensionObject>"#;
        assert_eq!(
            value_view(&set, &variable("Setpoint", -1, Some(written))),
            Some(ValueView::Structure {
                fields: setpoint_fields(),
                values: Some(vec![
                    FieldValue::scalar("Target", "21.5"),
                    FieldValue::scalar("Label", ""),
                    FieldValue::array("Steps", vec![]),
                ]),
            })
        );
        // 配列の Structure や、読めない値は扱わない
        assert_eq!(value_view(&set, &variable("Setpoint", 1, None)), None);
        assert_eq!(
            value_view(
                &set,
                &variable(
                    "Setpoint",
                    -1,
                    Some("<ExtensionObject><Body/></ExtensionObject>")
                )
            ),
            None
        );
    }

    #[test]
    fn views_only_variables() {
        let set = model();
        let data_type = set.find_node(&NodeId::numeric(1, 3001)).unwrap();
        assert_eq!(value_view(&set, data_type), None);
    }

    #[test]
    fn serializes_for_the_frontend() {
        let view = ValueView::Structure {
            fields: setpoint_fields()[2..].to_vec(),
            values: None,
        };
        assert_eq!(
            serde_json::to_value(view).unwrap(),
            serde_json::json!({
                "kind": "structure",
                "fields": [{ "name": "Steps", "typeName": "Int32", "isArray": true }],
            })
        );
        let array = ValueView::Array {
            type_name: "Double",
            items: None,
        };
        assert_eq!(
            serde_json::to_value(array).unwrap(),
            serde_json::json!({ "kind": "array", "typeName": "Double" })
        );
    }
}
