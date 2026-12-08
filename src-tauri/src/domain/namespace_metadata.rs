//! 名前空間メタデータ（Server の Namespaces の下に置く NamespaceMetadataType のインスタンス）を、
//! モデル情報（Model の ModelUri・Version・PublicationDate）から作る

use super::analog::alias_or_node_id;
use super::csv_nodes::own_namespace;
use super::editor::{insert_node, next_numeric_node_id, ns0, EditError, ParentLink};
use super::instantiate::{children, type_definition};
use super::property::find_property;
use super::references::defining_namespace;
use super::{NodeClass, NodeId, NodeSet, QualifiedName, UANode};
use crate::xml::variant::{array_value_xml, scalar_value_text, scalar_value_xml};

const HAS_PROPERTY_ID: u32 = 46;
const HAS_COMPONENT_ID: u32 = 47;
const NAMESPACES_ID: u32 = 11715;
const NAMESPACE_METADATA_TYPE_ID: u32 = 11616;
const NAMESPACE_URI: &str = "NamespaceUri";
const SYMBOLIC_NAME: &str = "NamespaceMetadata";

/// NamespaceMetadataType の Mandatory なプロパティ（BrowseName, DataType, ValueRank）
const PROPERTIES: [(&str, u32, i32); 7] = [
    (NAMESPACE_URI, 12, -1),
    ("NamespaceVersion", 12, -1),
    ("NamespacePublicationDate", 13, -1),
    ("IsNamespaceSubset", 1, -1),
    // IdType の配列
    ("StaticNodeIdTypes", 256, 1),
    // NumericRange の配列
    ("StaticNumericNodeIdRange", 291, 1),
    ("StaticStringNodeIdPattern", 12, -1),
];

/// プロパティの Value（書かないものは None）
fn value(name: &str, uri: &str, version: Option<&str>, date: Option<&str>) -> Option<String> {
    let scalar = |type_name: &str, text: &str| scalar_value_xml(type_name, text).ok();
    match name {
        NAMESPACE_URI => scalar("String", uri),
        "NamespaceVersion" => scalar("String", version?),
        "NamespacePublicationDate" => scalar("DateTime", date?),
        "IsNamespaceSubset" => scalar("Boolean", "false"),
        // NodeSet2.xml の NodeId は変わらない。数値の NodeId（IdType の Numeric = 0）
        "StaticNodeIdTypes" => array_value_xml("Int32", &["0".to_string()]).ok(),
        _ => None,
    }
}

/// この NodeSet の名前空間の NamespaceMetadata（NamespaceUri が `uri` のもの）
fn find_metadata(set: &NodeSet, uri: &str) -> Option<NodeId> {
    set.nodes
        .iter()
        .filter(|node| type_definition(set, node) == Some(ns0(NAMESPACE_METADATA_TYPE_ID)))
        .map(|node| node.node_id())
        .find(|id| {
            find_property(set, id, &QualifiedName::new(0, NAMESPACE_URI))
                .and_then(|(_, property)| scalar_value_text(property.value.as_deref()?))
                .as_deref()
                == Some(uri)
        })
        .cloned()
}

/// この NodeSet が定義する名前空間の NamespaceMetadata を作る。すでにあれば、
/// NamespaceVersion・NamespacePublicationDate をモデル情報に合わせ、足りないプロパティを足す。
/// BrowseName は名前空間 URI で、Server の Namespaces の子にする
pub(super) fn add_namespace_metadata(set: &mut NodeSet) -> Result<NodeId, EditError> {
    if set.namespace_uris.is_empty() {
        return Err(EditError::NoOwnNamespace);
    }
    let namespace = own_namespace(set);
    let uri = defining_namespace(set);
    let model = set.models.iter().find(|model| model.model_uri == uri);
    let version = model.and_then(|model| model.version.clone());
    let date = model.and_then(|model| model.publication_date.clone());

    let metadata = match find_metadata(set, &uri) {
        Some(existing) => existing,
        None => {
            let node_id = next_numeric_node_id(set, namespace);
            let parent = ParentLink {
                node_id: ns0(NAMESPACES_ID),
                reference_type: alias_or_node_id(set, HAS_COMPONENT_ID),
            };
            insert_node(
                set,
                NodeClass::Object,
                QualifiedName::new(namespace, uri.clone()),
                node_id.clone(),
                Some(parent),
                None,
            );
            let inserted = set.nodes.last_mut().expect("the node was just inserted");
            for reference in &mut inserted.base_mut().references {
                if reference.is_forward && reference.reference_type == "HasTypeDefinition" {
                    reference.target = ns0(NAMESPACE_METADATA_TYPE_ID);
                }
            }
            node_id
        }
    };

    // BrowseName は URI で識別子にならないので、NodeId 一覧 CSV のための名前を付ける
    if let Some(node) = set.nodes.iter_mut().find(|n| n.node_id() == &metadata) {
        node.base_mut()
            .symbolic_name
            .get_or_insert_with(|| SYMBOLIC_NAME.into());
    }

    let present: Vec<QualifiedName> = children(set, &metadata)
        .iter()
        .map(|(_, child)| child.base().browse_name.clone())
        .collect();
    for (name, data_type, value_rank) in PROPERTIES {
        let browse_name = QualifiedName::new(0, name);
        let value = value(name, &uri, version.as_deref(), date.as_deref());
        if present.contains(&browse_name) {
            // モデル情報から決まる値だけを合わせる
            let from_model = matches!(name, "NamespaceVersion" | "NamespacePublicationDate");
            if let (true, Some((index, _))) =
                (from_model, find_property(set, &metadata, &browse_name))
            {
                if let UANode::Variable(property) = &mut set.nodes[index] {
                    property.value = value;
                }
            }
            continue;
        }
        let property_id = next_numeric_node_id(set, namespace);
        let parent = ParentLink {
            node_id: metadata.clone(),
            reference_type: alias_or_node_id(set, HAS_PROPERTY_ID),
        };
        insert_node(
            set,
            NodeClass::Variable,
            browse_name,
            property_id,
            Some(parent),
            Some(metadata.clone()),
        );
        let data_type = alias_or_node_id(set, data_type);
        if let Some(UANode::Variable(property)) = set.nodes.last_mut() {
            property.data_type = data_type;
            property.value_rank = value_rank;
            property.value = value;
        }
    }
    Ok(metadata)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{validate, Edit, NodeSetEditor};
    use crate::xml::{read_nodeset, write_nodeset};

    const MODEL: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:vendor:pump</Uri></NamespaceUris>
  <Models>
    <Model ModelUri="urn:vendor:pump" Version="1.2.0" PublicationDate="2026-12-01T00:00:00Z"/>
  </Models>
  <Aliases>
    <Alias Alias="String">i=12</Alias>
    <Alias Alias="HasProperty">i=46</Alias>
    <Alias Alias="HasComponent">i=47</Alias>
  </Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Pump">
    <DisplayName>Pump</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=58</Reference></References>
  </UAObject>
</UANodeSet>"#;

    fn text(set: &NodeSet, owner: &NodeId, name: &str) -> Option<String> {
        let (_, property) = find_property(set, owner, &QualifiedName::new(0, name))?;
        scalar_value_text(property.value.as_deref()?)
    }

    #[test]
    fn creates_the_metadata_of_the_namespace_from_the_model() {
        let mut set = read_nodeset(MODEL).unwrap();
        let metadata = add_namespace_metadata(&mut set).unwrap();
        assert_eq!(metadata, NodeId::numeric(1, 2));
        let xml = write_nodeset(&set);
        assert!(
            xml.contains(r#"<UAObject NodeId="ns=1;i=2" BrowseName="1:urn:vendor:pump" SymbolicName="NamespaceMetadata">"#),
            "{xml}"
        );
        assert!(xml.contains(
            r#"<Reference ReferenceType="HasComponent" IsForward="false">i=11715</Reference>"#
        ));
        assert!(xml.contains(r#"<Reference ReferenceType="HasTypeDefinition">i=11616</Reference>"#));
        assert!(xml.contains(
            r#"<UAVariable NodeId="ns=1;i=7" BrowseName="StaticNodeIdTypes" ParentNodeId="ns=1;i=2" DataType="i=256" ValueRank="1">"#
        ));
        assert_eq!(
            text(&set, &metadata, "NamespaceUri").as_deref(),
            Some("urn:vendor:pump")
        );
        assert_eq!(
            text(&set, &metadata, "NamespaceVersion").as_deref(),
            Some("1.2.0")
        );
        assert_eq!(
            text(&set, &metadata, "NamespacePublicationDate").as_deref(),
            Some("2026-12-01T00:00:00Z")
        );
        assert_eq!(
            text(&set, &metadata, "IsNamespaceSubset").as_deref(),
            Some("false")
        );
        assert_eq!(text(&set, &metadata, "StaticStringNodeIdPattern"), None);
        let names: Vec<String> = children(&set, &metadata)
            .iter()
            .map(|(reference, child)| format!("{reference} {}", child.base().browse_name))
            .collect();
        assert_eq!(names.len(), 7);
        assert!(names.iter().all(|name| name.starts_with("HasProperty ")));
        assert_eq!(validate(&set), []);
        assert_eq!(read_nodeset(&xml).unwrap().nodes, set.nodes);
    }

    #[test]
    fn updates_the_existing_metadata_instead_of_adding_another() {
        let mut set = read_nodeset(MODEL).unwrap();
        let metadata = add_namespace_metadata(&mut set).unwrap();
        let count = set.nodes.len();
        // 手で直した値は残し、消したプロパティは足す
        let (pattern, _) =
            find_property(&set, &metadata, &QualifiedName::new(0, "IsNamespaceSubset")).unwrap();
        if let UANode::Variable(property) = &mut set.nodes[pattern] {
            property.value = scalar_value_xml("Boolean", "true").ok();
        }
        let (removed, _) = find_property(
            &set,
            &metadata,
            &QualifiedName::new(0, "StaticNumericNodeIdRange"),
        )
        .unwrap();
        set.nodes.remove(removed);
        set.models[0].version = Some("2.0.0".into());
        set.models[0].publication_date = None;

        assert_eq!(add_namespace_metadata(&mut set), Ok(metadata.clone()));
        assert_eq!(set.nodes.len(), count);
        assert_eq!(
            text(&set, &metadata, "NamespaceVersion").as_deref(),
            Some("2.0.0")
        );
        assert_eq!(text(&set, &metadata, "NamespacePublicationDate"), None);
        assert_eq!(
            text(&set, &metadata, "IsNamespaceSubset").as_deref(),
            Some("true")
        );
        assert!(find_property(
            &set,
            &metadata,
            &QualifiedName::new(0, "StaticNumericNodeIdRange")
        )
        .is_some());
    }

    #[test]
    fn names_an_existing_metadata_that_has_no_symbolic_name() {
        let mut set = read_nodeset(MODEL).unwrap();
        let metadata = add_namespace_metadata(&mut set).unwrap();
        let index = set
            .nodes
            .iter()
            .position(|n| n.node_id() == &metadata)
            .unwrap();
        set.nodes[index].base_mut().symbolic_name = None;
        add_namespace_metadata(&mut set).unwrap();
        assert_eq!(
            set.nodes[index].base().symbolic_name.as_deref(),
            Some("NamespaceMetadata")
        );
        // 付いている名前は変えない
        set.nodes[index].base_mut().symbolic_name = Some("PumpMetadata".into());
        add_namespace_metadata(&mut set).unwrap();
        assert_eq!(
            set.nodes[index].base().symbolic_name.as_deref(),
            Some("PumpMetadata")
        );
    }

    #[test]
    fn works_without_a_model_but_needs_a_namespace() {
        let mut set = read_nodeset(MODEL).unwrap();
        set.models.clear();
        let metadata = add_namespace_metadata(&mut set).unwrap();
        assert_eq!(
            text(&set, &metadata, "NamespaceUri").as_deref(),
            Some("urn:vendor:pump")
        );
        assert_eq!(text(&set, &metadata, "NamespaceVersion"), None);

        let mut empty = NodeSet::default();
        assert_eq!(
            add_namespace_metadata(&mut empty),
            Err(EditError::NoOwnNamespace)
        );
        assert_eq!(empty, NodeSet::default());
    }

    #[test]
    fn the_editor_adds_the_metadata_as_one_step() {
        let mut editor = NodeSetEditor::new(read_nodeset(MODEL).unwrap());
        let edit: Edit =
            serde_json::from_value(serde_json::json!({ "type": "addNamespaceMetadata" })).unwrap();
        assert_eq!(editor.apply(edit), Ok(Some(NodeId::numeric(1, 2))));
        assert_eq!(editor.set().nodes.len(), 9);
        editor.undo().unwrap();
        assert_eq!(editor.set().nodes.len(), 1);
    }
}
