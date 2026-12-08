//! AddIn（HasAddIn でつなぐ Object）の既定の BrowseName。
//! AddIn の型は、インスタンスの BrowseName を DefaultInstanceBrowseName プロパティで決めている

use std::collections::HashSet;

use super::instantiate::Types;
use super::members::type_chain;
use super::property::find_property;
use super::references::ReferenceLibrary;
use super::{NodeId, NodeSet, QualifiedName};
use crate::xml::element::parse_element;

const DEFAULT_INSTANCE_BROWSE_NAME: &str = "DefaultInstanceBrowseName";

/// 型 `type_id`（またはその上位の型）の DefaultInstanceBrowseName プロパティの値。
/// 名前空間番号は編集中の NodeSet の番号に直す。プロパティが無い・読めない・直せないなら None
pub fn default_instance_browse_name(
    set: &NodeSet,
    library: &ReferenceLibrary,
    type_id: &NodeId,
) -> Option<QualifiedName> {
    let types = Types {
        local: set,
        library,
    };
    let mut chain = Vec::new();
    type_chain(&types, type_id, &mut HashSet::new(), &mut chain);
    let property_name = QualifiedName::new(0, DEFAULT_INSTANCE_BROWSE_NAME);
    chain.into_iter().find_map(|(source, type_node)| {
        let (_, property) = find_property(source.set, type_node.node_id(), &property_name)?;
        let name = qualified_name_from_value(property.value.as_deref()?)?;
        source.qualified_name(&name).ok()
    })
}

/// 値の XML（`QualifiedName`）を読む
fn qualified_name_from_value(raw: &str) -> Option<QualifiedName> {
    let root = parse_element(raw)?;
    if root.name != "QualifiedName" {
        return None;
    }
    let mut namespace_index = 0;
    let mut name = None;
    for child in &root.children {
        match child.name.as_str() {
            "NamespaceIndex" => namespace_index = child.text.parse().ok()?,
            "Name" => name = Some(child.text.clone()).filter(|text| !text.is_empty()),
            _ => return None,
        }
    }
    Some(QualifiedName::new(namespace_index, name?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::references::ReferenceNodeSet;
    use crate::xml::read_nodeset;

    fn property(node_id: &str, parent: &str, value: &str) -> String {
        format!(
            r#"<UAVariable NodeId="{node_id}" BrowseName="DefaultInstanceBrowseName" ParentNodeId="{parent}" DataType="QualifiedName">
    <DisplayName>DefaultInstanceBrowseName</DisplayName>
    <References>
      <Reference ReferenceType="HasProperty" IsForward="false">{parent}</Reference>
    </References>
    <Value>{value}</Value>
  </UAVariable>"#
        )
    }

    const NAME: &str = r#"<uax:QualifiedName><uax:NamespaceIndex>1</uax:NamespaceIndex><uax:Name>Identification</uax:Name></uax:QualifiedName>"#;

    fn nodeset(uris: &str, nodes: &str) -> NodeSet {
        read_nodeset(&format!(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd" xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd">
  <NamespaceUris>{uris}</NamespaceUris>
  <Aliases><Alias Alias="HasProperty">i=46</Alias><Alias Alias="HasSubtype">i=45</Alias></Aliases>
  {nodes}
</UANodeSet>"#
        ))
        .unwrap()
    }

    fn object_type(node_id: &str, name: &str, supertype: &str) -> String {
        format!(
            r#"<UAObjectType NodeId="{node_id}" BrowseName="1:{name}">
    <DisplayName>{name}</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">{supertype}</Reference></References>
  </UAObjectType>"#
        )
    }

    fn id(value: u32) -> NodeId {
        NodeId::numeric(1, value)
    }

    #[test]
    fn reads_the_default_name_of_a_type_and_of_its_supertypes() {
        let set = nodeset(
            "<Uri>urn:vendor</Uri>",
            &[
                object_type("ns=1;i=1", "IdentificationType", "i=58"),
                property("ns=1;i=2", "ns=1;i=1", NAME),
                object_type("ns=1;i=3", "PumpIdentificationType", "ns=1;i=1"),
                object_type("ns=1;i=4", "PlainType", "i=58"),
            ]
            .join("\n"),
        );
        let library = ReferenceLibrary::default();
        let expected = Some(QualifiedName::new(1, "Identification"));
        assert_eq!(
            default_instance_browse_name(&set, &library, &id(1)),
            expected
        );
        assert_eq!(
            default_instance_browse_name(&set, &library, &id(3)),
            expected
        );
        assert_eq!(default_instance_browse_name(&set, &library, &id(4)), None);
        assert_eq!(default_instance_browse_name(&set, &library, &id(9)), None);
    }

    #[test]
    fn maps_the_namespace_of_names_of_reference_nodesets() {
        // 参照用 NodeSet では ns=1、編集中の NodeSet では ns=2
        let machinery = nodeset(
            "<Uri>urn:machinery</Uri>",
            &[
                object_type("ns=1;i=1", "MachineIdentificationType", "i=58"),
                property("ns=1;i=2", "ns=1;i=1", NAME),
            ]
            .join("\n"),
        );
        let mut library = ReferenceLibrary::default();
        library.add(ReferenceNodeSet {
            name: "machinery.xml".into(),
            path: "/machinery.xml".into(),
            set: machinery,
        });
        let set = nodeset("<Uri>urn:vendor</Uri><Uri>urn:machinery</Uri>", "");
        assert_eq!(
            default_instance_browse_name(&set, &library, &NodeId::numeric(2, 1)),
            Some(QualifiedName::new(2, "Identification"))
        );
        // 名前空間が編集中の NodeSet に無ければ使えない
        let set = nodeset("<Uri>urn:vendor</Uri>", "");
        assert_eq!(
            default_instance_browse_name(&set, &library, &NodeId::numeric(2, 1)),
            None
        );
    }

    #[test]
    fn ignores_values_that_are_not_qualified_names() {
        for value in [
            "<uax:String>Identification</uax:String>",
            "<uax:QualifiedName><uax:NamespaceIndex>x</uax:NamespaceIndex><uax:Name>A</uax:Name></uax:QualifiedName>",
            "<uax:QualifiedName><uax:NamespaceIndex>1</uax:NamespaceIndex></uax:QualifiedName>",
            "<uax:QualifiedName><uax:Other>1</uax:Other></uax:QualifiedName>",
            "<uax:QualifiedName>",
        ] {
            assert_eq!(qualified_name_from_value(value), None, "{value}");
        }
        assert_eq!(
            qualified_name_from_value("<QualifiedName><Name>Lock</Name></QualifiedName>"),
            Some(QualifiedName::new(0, "Lock"))
        );
    }

    #[test]
    fn mandatory_add_ins_of_a_type_are_instantiated_and_validated() {
        use crate::domain::{validate, Edit, NodeSetEditor, ValidationIssue};
        let add_in = r#"<UAObject NodeId="ns=1;i=11" BrowseName="1:Identification" ParentNodeId="ns=1;i=10">
    <DisplayName>Identification</DisplayName>
    <References>
      <Reference ReferenceType="i=17604" IsForward="false">ns=1;i=10</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=58</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
    </References>
  </UAObject>"#;
        let set = nodeset(
            "<Uri>urn:vendor</Uri>",
            &[object_type("ns=1;i=10", "PumpType", "i=58"), add_in.into()].join("\n"),
        );
        let mut editor = NodeSetEditor::new(set);
        let pump = editor
            .apply(Edit::Instantiate {
                type_id: id(10),
                browse_name: Some(QualifiedName::new(1, "Pump1")),
                parent: None,
            })
            .unwrap()
            .unwrap();
        let copy = editor
            .set()
            .nodes
            .iter()
            .find(|n| n.node_id() != &id(11) && n.base().browse_name.name == "Identification")
            .unwrap();
        assert_eq!(copy.base().references[0].reference_type, "i=17604");
        assert_eq!(copy.base().references[0].target, pump);
        assert_eq!(validate(editor.set()), vec![]);

        editor
            .apply(Edit::DeleteNode {
                node_id: copy.node_id().clone(),
            })
            .unwrap();
        assert!(matches!(
            validate(editor.set()).as_slice(),
            [ValidationIssue::MissingMandatoryChild { .. }]
        ));
    }
}
