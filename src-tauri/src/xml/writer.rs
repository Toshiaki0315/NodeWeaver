//! ドメインモデル（`NodeSet`）→ NodeSet2.xml の書き出し

use std::io;

use quick_xml::events::{BytesDecl, BytesText, Event};
use quick_xml::Writer;

use crate::domain::{LocalizedText, NodeId, NodeSet, Reference, UANode};

use crate::domain::defaults;

type XmlWriter = Writer<Vec<u8>>;

const ROOT_ATTRIBUTES: [(&str, &str); 3] = [
    ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
    ("xmlns:xsd", "http://www.w3.org/2001/XMLSchema"),
    ("xmlns", "http://opcfoundation.org/UA/2011/03/UANodeSet.xsd"),
];

/// `NodeSet` を NodeSet2.xml 文字列にシリアライズする。
///
/// 仕様上の既定値と等しい属性（`ValueRank="-1"`, `IsAbstract="false"` など）は省略する。
pub fn write_nodeset(set: &NodeSet) -> String {
    let mut writer = Writer::new_with_indent(Vec::new(), b' ', 2);
    write_document(&mut writer, set).expect("writing to an in-memory buffer cannot fail");
    let mut xml = String::from_utf8(writer.into_inner()).expect("quick-xml emits UTF-8");
    xml.push('\n');
    xml
}

fn write_document(w: &mut XmlWriter, set: &NodeSet) -> io::Result<()> {
    w.write_event(Event::Decl(BytesDecl::new("1.0", Some("utf-8"), None)))?;
    let root = w
        .create_element("UANodeSet")
        .with_attributes(ROOT_ATTRIBUTES);
    if set.namespace_uris.is_empty() && set.aliases.is_empty() && set.nodes.is_empty() {
        root.write_empty()?;
        return Ok(());
    }
    root.write_inner_content(|w| {
        if !set.namespace_uris.is_empty() {
            w.create_element("NamespaceUris").write_inner_content(|w| {
                for uri in &set.namespace_uris {
                    w.create_element("Uri")
                        .write_text_content(BytesText::new(uri))?;
                }
                Ok(())
            })?;
        }
        if !set.aliases.is_empty() {
            w.create_element("Aliases").write_inner_content(|w| {
                for alias in &set.aliases {
                    w.create_element("Alias")
                        .with_attribute(("Alias", alias.alias.as_str()))
                        .write_text_content(BytesText::new(&alias.node_id.to_string()))?;
                }
                Ok(())
            })?;
        }
        for node in &set.nodes {
            write_node(w, node)?;
        }
        Ok(())
    })?;
    Ok(())
}

/// 既定値と異なる場合のみ属性を追加する
fn push_unless_default<T: PartialEq + ToString>(
    attributes: &mut Vec<(&'static str, String)>,
    name: &'static str,
    value: &T,
    default: &T,
) {
    if value != default {
        attributes.push((name, value.to_string()));
    }
}

fn push_optional(
    attributes: &mut Vec<(&'static str, String)>,
    name: &'static str,
    value: Option<impl ToString>,
) {
    if let Some(value) = value {
        attributes.push((name, value.to_string()));
    }
}

fn node_attributes(node: &UANode) -> Vec<(&'static str, String)> {
    let base = node.base();
    let mut attrs = vec![
        ("NodeId", base.node_id.to_string()),
        ("BrowseName", base.browse_name.to_string()),
    ];
    let a = &mut attrs;
    let parent = |a: &mut Vec<_>, parent: &Option<NodeId>| {
        push_optional(a, "ParentNodeId", parent.as_ref());
    };
    match node {
        UANode::Object(n) => {
            parent(a, &n.parent_node_id);
            push_unless_default(
                a,
                "EventNotifier",
                &n.event_notifier,
                &defaults::EVENT_NOTIFIER,
            );
        }
        UANode::Variable(n) => {
            parent(a, &n.parent_node_id);
            push_unless_default(a, "DataType", &n.data_type.as_str(), &defaults::DATA_TYPE);
            push_unless_default(a, "ValueRank", &n.value_rank, &defaults::VALUE_RANK);
            push_optional(a, "ArrayDimensions", n.array_dimensions.as_ref());
            push_unless_default(a, "AccessLevel", &n.access_level, &defaults::ACCESS_LEVEL);
        }
        UANode::Method(n) => {
            parent(a, &n.parent_node_id);
            push_unless_default(a, "Executable", &n.executable, &defaults::EXECUTABLE);
        }
        UANode::ObjectType(n) => {
            push_unless_default(a, "IsAbstract", &n.is_abstract, &defaults::IS_ABSTRACT);
        }
        UANode::VariableType(n) => {
            push_unless_default(a, "DataType", &n.data_type.as_str(), &defaults::DATA_TYPE);
            push_unless_default(a, "ValueRank", &n.value_rank, &defaults::VALUE_RANK);
            push_optional(a, "ArrayDimensions", n.array_dimensions.as_ref());
            push_unless_default(a, "IsAbstract", &n.is_abstract, &defaults::IS_ABSTRACT);
        }
        UANode::DataType(n) => {
            push_unless_default(a, "IsAbstract", &n.is_abstract, &defaults::IS_ABSTRACT);
        }
        UANode::ReferenceType(n) => {
            push_unless_default(a, "IsAbstract", &n.is_abstract, &defaults::IS_ABSTRACT);
            push_unless_default(a, "Symmetric", &n.symmetric, &defaults::SYMMETRIC);
        }
    }
    attrs
}

fn write_node(w: &mut XmlWriter, node: &UANode) -> io::Result<()> {
    let base = node.base();
    let attributes = node_attributes(node);
    w.create_element(node.node_class().element_name())
        .with_attributes(attributes.iter().map(|(k, v)| (*k, v.as_str())))
        .write_inner_content(|w| {
            write_localized_text(w, "DisplayName", &base.display_name)?;
            if let Some(description) = &base.description {
                write_localized_text(w, "Description", description)?;
            }
            if !base.references.is_empty() {
                write_references(w, &base.references)?;
            }
            if let UANode::ReferenceType(n) = node {
                if let Some(inverse_name) = &n.inverse_name {
                    write_localized_text(w, "InverseName", inverse_name)?;
                }
            }
            Ok(())
        })?;
    Ok(())
}

fn write_localized_text(w: &mut XmlWriter, name: &str, text: &LocalizedText) -> io::Result<()> {
    let mut element = w.create_element(name);
    if let Some(locale) = &text.locale {
        element = element.with_attribute(("Locale", locale.as_str()));
    }
    element.write_text_content(BytesText::new(&text.text))?;
    Ok(())
}

fn write_references(w: &mut XmlWriter, references: &[Reference]) -> io::Result<()> {
    w.create_element("References").write_inner_content(|w| {
        for reference in references {
            let mut element = w
                .create_element("Reference")
                .with_attribute(("ReferenceType", reference.reference_type.as_str()));
            if reference.is_forward != defaults::IS_FORWARD {
                element = element.with_attribute(("IsForward", "false"));
            }
            element.write_text_content(BytesText::new(&reference.target.to_string()))?;
        }
        Ok(())
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        Alias, LocalizedText, NodeBase, NodeId, QualifiedName, Reference, UADataType, UAMethod,
        UANode, UAObject, UAObjectType, UAReferenceType, UAVariable, UAVariableType,
    };
    use crate::xml::read_nodeset;

    const MINIMAL: &str = include_str!("../../tests/fixtures/minimal_nodeset2.xml");

    fn base(id: u32, name: &str) -> NodeBase {
        NodeBase::new(NodeId::numeric(1, id), QualifiedName::new(1, name))
    }

    fn reference(reference_type: &str, is_forward: bool, target: NodeId) -> Reference {
        Reference {
            reference_type: reference_type.into(),
            is_forward,
            target,
        }
    }

    #[test]
    fn writes_expected_document() {
        let mut object_base = NodeBase::new(
            NodeId::numeric(1, 1),
            QualifiedName::new(1, r#"Pump & "Motor""#),
        );
        object_base.display_name = LocalizedText::new("Pump");
        object_base.description = Some(LocalizedText {
            locale: Some("en".into()),
            text: "Main <pump>".into(),
        });
        object_base.references = vec![
            reference("Organizes", false, NodeId::numeric(0, 85)),
            reference("HasComponent", true, NodeId::numeric(1, 2)),
        ];
        let set = NodeSet {
            namespace_uris: vec!["urn:a&b".into()],
            aliases: vec![Alias {
                alias: "HasComponent".into(),
                node_id: NodeId::numeric(0, 47),
            }],
            nodes: vec![
                UANode::Object(UAObject {
                    base: object_base,
                    parent_node_id: Some(NodeId::numeric(0, 85)),
                    event_notifier: 1,
                }),
                UANode::Variable(UAVariable {
                    base: base(2, "Speed"),
                    parent_node_id: None,
                    data_type: "Double".into(),
                    value_rank: -1,
                    array_dimensions: None,
                    access_level: 1,
                }),
            ],
        };

        let expected = r#"<?xml version="1.0" encoding="utf-8"?>
<UANodeSet xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris>
    <Uri>urn:a&amp;b</Uri>
  </NamespaceUris>
  <Aliases>
    <Alias Alias="HasComponent">i=47</Alias>
  </Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Pump &amp; &quot;Motor&quot;" ParentNodeId="i=85" EventNotifier="1">
    <DisplayName>Pump</DisplayName>
    <Description Locale="en">Main &lt;pump&gt;</Description>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:Speed" DataType="Double">
    <DisplayName>Speed</DisplayName>
  </UAVariable>
</UANodeSet>
"#;
        assert_eq!(write_nodeset(&set), expected);
    }

    #[test]
    fn writes_empty_nodeset_as_empty_root() {
        let xml = write_nodeset(&NodeSet::default());
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<UANodeSet "));
        assert!(xml.ends_with("/>\n"));
        assert!(!xml.contains("NamespaceUris"));
        assert!(!xml.contains("Aliases"));
        assert_eq!(read_nodeset(&xml).unwrap(), NodeSet::default());
    }

    #[test]
    fn omits_default_attributes() {
        let set = NodeSet {
            nodes: vec![
                UANode::Variable(UAVariable {
                    base: base(1, "V"),
                    parent_node_id: None,
                    data_type: "i=24".into(),
                    value_rank: -1,
                    array_dimensions: None,
                    access_level: 1,
                }),
                UANode::Method(UAMethod {
                    base: base(2, "M"),
                    parent_node_id: None,
                    executable: true,
                }),
                UANode::ReferenceType(UAReferenceType {
                    base: base(3, "R"),
                    is_abstract: false,
                    symmetric: false,
                    inverse_name: None,
                }),
            ],
            ..NodeSet::default()
        };
        let xml = write_nodeset(&set);
        for attribute in [
            "DataType",
            "ValueRank",
            "AccessLevel",
            "Executable",
            "IsAbstract",
            "Symmetric",
            "ParentNodeId",
            "EventNotifier",
            "<References",
            "<InverseName",
            "<Description",
        ] {
            assert!(
                !xml.contains(attribute),
                "{attribute} should be omitted:\n{xml}"
            );
        }
    }

    /// 全ノードクラス・全オプション属性を既定値以外で持つ NodeSet
    fn rich_nodeset() -> NodeSet {
        let mut localized = base(1, "ObjType");
        localized.display_name = LocalizedText {
            locale: Some("ja".into()),
            text: "オブジェクト型".into(),
        };
        localized.references = vec![reference("HasSubtype", false, NodeId::numeric(0, 58))];
        NodeSet {
            namespace_uris: vec!["urn:one".into(), "urn:two".into()],
            aliases: vec![
                Alias {
                    alias: "Boolean".into(),
                    node_id: NodeId::numeric(0, 1),
                },
                Alias {
                    alias: "HasSubtype".into(),
                    node_id: NodeId::numeric(0, 45),
                },
            ],
            nodes: vec![
                UANode::ObjectType(UAObjectType {
                    base: localized,
                    is_abstract: true,
                }),
                UANode::VariableType(UAVariableType {
                    base: base(2, "VarType"),
                    data_type: "Boolean".into(),
                    value_rank: 1,
                    array_dimensions: Some("4".into()),
                    is_abstract: true,
                }),
                UANode::DataType(UADataType {
                    base: base(3, "DT"),
                    is_abstract: true,
                }),
                UANode::ReferenceType(UAReferenceType {
                    base: base(4, "Drives"),
                    is_abstract: true,
                    symmetric: true,
                    inverse_name: Some(LocalizedText {
                        locale: Some("en".into()),
                        text: "DrivenBy".into(),
                    }),
                }),
                UANode::Object(UAObject {
                    base: base(5, "Obj"),
                    parent_node_id: None,
                    event_notifier: 0,
                }),
                UANode::Variable(UAVariable {
                    base: base(6, "Var"),
                    parent_node_id: Some(NodeId::numeric(1, 5)),
                    data_type: "ns=1;i=3".into(),
                    value_rank: 2,
                    array_dimensions: Some("2,3".into()),
                    access_level: 3,
                }),
                UANode::Method(UAMethod {
                    base: base(7, "Start"),
                    parent_node_id: Some(NodeId::string(1, "Obj;x")),
                    executable: false,
                }),
                UANode::VariableType(UAVariableType {
                    base: base(8, "DefaultVarType"),
                    data_type: "i=24".into(),
                    value_rank: -1,
                    array_dimensions: None,
                    is_abstract: false,
                }),
            ],
        }
    }

    #[test]
    fn round_trips_every_node_class() {
        let set = rich_nodeset();
        let xml = write_nodeset(&set);
        assert_eq!(read_nodeset(&xml).unwrap(), set, "xml:\n{xml}");
    }

    #[test]
    fn round_trips_minimal_fixture() {
        let set = read_nodeset(MINIMAL).unwrap();
        let rewritten = write_nodeset(&set);
        assert_eq!(read_nodeset(&rewritten).unwrap(), set);
        // 2 回目以降の書き出しは安定している
        assert_eq!(write_nodeset(&read_nodeset(&rewritten).unwrap()), rewritten);
    }
}
