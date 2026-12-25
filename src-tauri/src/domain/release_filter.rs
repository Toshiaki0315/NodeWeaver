//! ReleaseStatus（Draft・Deprecated など）で、書き出すノードを絞り込む

use std::collections::HashSet;

use super::instantiate::children;
use super::standard_ids::{HAS_INTERFACE_ID, HAS_TYPE_DEFINITION_ID};
use super::subset::{dependencies, retain_nodes};
use super::{NodeId, NodeSet, ReferenceLibrary, ReleaseStatus};

/// ReleaseStatus が `excluded` のノードと、それが無いと成り立たないノード（子孫、子型、
/// インスタンス、その DataType を使う Variable など）を除いた NodeSet。
/// 除いたノードへの参照・除いた参照型の参照も除く（階層参照の子は親と一緒に除くので、親を失うノードは無い）
pub fn without_release_status(
    set: &NodeSet,
    library: &ReferenceLibrary,
    excluded: &[ReleaseStatus],
) -> NodeSet {
    if excluded.is_empty() {
        return set.clone();
    }
    let removed = removed_nodes(set, library, excluded);
    retain_nodes(set, |node_id| !removed.contains(node_id))
}

/// 除くノードの NodeId
fn removed_nodes(
    set: &NodeSet,
    library: &ReferenceLibrary,
    excluded: &[ReleaseStatus],
) -> HashSet<NodeId> {
    let mut removed: HashSet<NodeId> = set
        .nodes
        .iter()
        .filter(|node| excluded.contains(&node.base().release_status))
        .map(|node| node.node_id().clone())
        .collect();
    loop {
        let mut more: Vec<NodeId> = Vec::new();
        for node in &set.nodes {
            if removed.contains(node.node_id()) {
                more.extend(
                    children(set, library, node.node_id())
                        .into_iter()
                        .map(|(_, child)| child.node_id().clone()),
                );
            } else if dependencies(set, node, &[HAS_TYPE_DEFINITION_ID, HAS_INTERFACE_ID])
                .iter()
                .any(|dependency| removed.contains(dependency))
            {
                more.push(node.node_id().clone());
            }
        }
        let before = removed.len();
        removed.extend(more);
        if removed.len() == before {
            return removed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draft の DataType Mode、それを使う Variable、Deprecated の型 OldPumpType とその子・子型・インスタンス
    const XML: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:pump</Uri></NamespaceUris>
  <Aliases><Alias Alias="HasComponent">i=47</Alias><Alias Alias="Feeds">ns=1;i=50</Alias></Aliases>
  <UADataType NodeId="ns=1;i=1" BrowseName="1:Mode" ReleaseStatus="Draft">
    <DisplayName>Mode</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
  </UADataType>
  <UAObjectType NodeId="ns=1;i=10" BrowseName="1:OldPumpType" ReleaseStatus="Deprecated">
    <DisplayName>OldPumpType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=11" BrowseName="1:Speed" ParentNodeId="ns=1;i=10" DataType="Double">
    <DisplayName>Speed</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=10</Reference></References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=12" BrowseName="1:NewPumpType">
    <DisplayName>NewPumpType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=10</Reference></References>
  </UAObjectType>
  <UAObject NodeId="ns=1;i=20" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="Organizes">ns=1;i=21</Reference>
      <Reference ReferenceType="Feeds">ns=1;i=22</Reference>
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=21" BrowseName="1:OldPump">
    <DisplayName>OldPump</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">ns=1;i=10</Reference></References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=22" BrowseName="1:Mode" DataType="ns=1;i=1">
    <DisplayName>Mode</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=20</Reference></References>
  </UAVariable>
  <UAVariable NodeId="ns=1;i=23" BrowseName="1:Level" DataType="Double">
    <DisplayName>Level</DisplayName>
    <References><Reference ReferenceType="Feeds" IsForward="false">ns=1;i=20</Reference></References>
  </UAVariable>
  <UAReferenceType NodeId="ns=1;i=50" BrowseName="1:Feeds" ReleaseStatus="Draft">
    <DisplayName>Feeds</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=35</Reference></References>
  </UAReferenceType>
</UANodeSet>"#;

    fn set() -> NodeSet {
        crate::xml::read_nodeset(XML).unwrap()
    }

    fn ids(set: &NodeSet) -> Vec<String> {
        set.nodes.iter().map(|n| n.node_id().to_string()).collect()
    }

    #[test]
    fn keeps_every_node_when_nothing_is_excluded() {
        assert_eq!(
            without_release_status(&set(), &ReferenceLibrary::default(), &[]),
            set()
        );
        // ReleaseStatus の無いノードは Released
        assert_eq!(
            ids(&without_release_status(
                &set(),
                &ReferenceLibrary::default(),
                &[ReleaseStatus::Released]
            )),
            ["ns=1;i=1", "ns=1;i=10", "ns=1;i=50"]
        );
    }

    #[test]
    fn drops_deprecated_types_with_their_children_subtypes_and_instances() {
        let filtered = without_release_status(
            &set(),
            &ReferenceLibrary::default(),
            &[ReleaseStatus::Deprecated],
        );
        assert_eq!(
            ids(&filtered),
            [
                "ns=1;i=1",
                "ns=1;i=20",
                "ns=1;i=22",
                "ns=1;i=23",
                "ns=1;i=50"
            ]
        );
        // 残さないノードへの参照は除く
        let plant = filtered.find_node(&NodeId::numeric(1, 20)).unwrap();
        assert!(plant
            .base()
            .references
            .iter()
            .all(|r| r.target != NodeId::numeric(1, 21)));
    }

    #[test]
    fn drops_variables_of_draft_data_types_and_references_of_draft_types() {
        let filtered = without_release_status(
            &set(),
            &ReferenceLibrary::default(),
            &[ReleaseStatus::Draft],
        );
        assert_eq!(
            ids(&filtered),
            [
                "ns=1;i=10",
                "ns=1;i=11",
                "ns=1;i=12",
                "ns=1;i=20",
                "ns=1;i=21",
                "ns=1;i=23"
            ]
        );
        // Draft の参照型 Feeds の参照は除く（参照していたノードは残す）
        let plant = filtered.find_node(&NodeId::numeric(1, 20)).unwrap();
        assert!(plant
            .base()
            .references
            .iter()
            .all(|r| r.reference_type != "Feeds"));
        let level = filtered.find_node(&NodeId::numeric(1, 23)).unwrap();
        assert!(level.base().references.is_empty());
    }
}
