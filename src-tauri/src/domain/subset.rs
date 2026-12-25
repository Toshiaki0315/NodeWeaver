//! 選んだノードと、それが依存するノードだけの NodeSet（部分的な NodeSet の書き出し）

use std::collections::HashSet;

use super::hierarchy::HierarchicalTypes;
use super::instantiate::{children, supertype};
use super::reference_type::is_reference_type;
use super::standard_ids::{
    alias_or_node_id, ns0, HAS_ENCODING_ID, HAS_INTERFACE_ID, HAS_TYPE_DEFINITION_ID,
    OBJECTS_FOLDER_ID,
};
use super::{NodeId, NodeSet, Reference, ReferenceLibrary, UANode};

const ORGANIZES_ID: u32 = 35;

/// `roots` のノードとその子孫、それらが依存するノード（TypeDefinition・上位の型・Interface・
/// DataType・参照型・DataType の Encoding と、そのそれぞれの子孫）だけを残した NodeSet。
/// 子孫は `library`（参照用 NodeSet）の参照型も使ってたどる。残さないノードへの参照は除き、親を失ったインスタンスは Objects フォルダの下に置く
pub fn subset_nodeset(set: &NodeSet, library: &ReferenceLibrary, roots: &[NodeId]) -> NodeSet {
    let included = included_nodes(set, library, roots);
    let mut subset = retain_nodes(set, |node_id| included.contains(node_id));
    attach_orphans(set, library, &mut subset);
    subset
}

/// `keep` が真のノードだけを残した NodeSet。残さないノードへの参照、残さない参照型の参照は除く。
/// 親を失ったノードはそのまま（[`attach_orphans`] で Objects フォルダの下に置ける）
pub(super) fn retain_nodes(set: &NodeSet, keep: impl Fn(&NodeId) -> bool) -> NodeSet {
    let local_namespaces: HashSet<u16> = set
        .nodes
        .iter()
        .map(|node| node.node_id().namespace_index)
        .collect();
    let dropped =
        |target: &NodeId| local_namespaces.contains(&target.namespace_index) && !keep(target);

    let mut nodes: Vec<UANode> = set
        .nodes
        .iter()
        .filter(|node| keep(node.node_id()))
        .cloned()
        .collect();
    for node in &mut nodes {
        let base = node.base_mut();
        base.references.retain(|r| {
            !dropped(&r.target)
                && !set
                    .resolve_node_id(&r.reference_type)
                    .is_ok_and(|reference_type| dropped(&reference_type))
        });
        match node {
            UANode::Object(n) if n.parent_node_id.as_ref().is_some_and(dropped) => {
                n.parent_node_id = None;
            }
            UANode::Variable(n) if n.parent_node_id.as_ref().is_some_and(dropped) => {
                n.parent_node_id = None;
            }
            UANode::Method(n) if n.parent_node_id.as_ref().is_some_and(dropped) => {
                n.parent_node_id = None;
            }
            _ => {}
        }
    }
    NodeSet {
        nodes,
        ..set.clone()
    }
}

/// 残すノードの NodeId
fn included_nodes(set: &NodeSet, library: &ReferenceLibrary, roots: &[NodeId]) -> HashSet<NodeId> {
    let mut included = HashSet::new();
    let mut pending: Vec<NodeId> = roots.to_vec();
    while let Some(node_id) = pending.pop() {
        let Some(node) = set.find_node(&node_id) else {
            continue;
        };
        if !included.insert(node_id.clone()) {
            continue;
        }
        pending.extend(
            children(set, library, &node_id)
                .into_iter()
                .map(|(_, child)| child.node_id().clone()),
        );
        pending.extend(dependencies(
            set,
            node,
            &[HAS_TYPE_DEFINITION_ID, HAS_INTERFACE_ID, HAS_ENCODING_ID],
        ));
        pending.extend(
            node.base()
                .references
                .iter()
                .filter_map(|r| set.resolve_node_id(&r.reference_type).ok()),
        );
    }
    included
}

/// ノードが無いと成り立たないノード: 上位の型、`reference_types` の順方向の参照先、
/// Variable・VariableType の DataType、DataType の定義のフィールドの DataType
pub(super) fn dependencies(set: &NodeSet, node: &UANode, reference_types: &[u32]) -> Vec<NodeId> {
    let mut found: Vec<NodeId> = supertype(set, node.node_id()).into_iter().collect();
    found.extend(
        node.base()
            .references
            .iter()
            .filter(|r| {
                r.is_forward
                    && reference_types
                        .iter()
                        .any(|id| is_reference_type(set, &r.reference_type, *id))
            })
            .map(|r| r.target.clone()),
    );
    let data_types: Vec<&str> = match node {
        UANode::Variable(n) => vec![n.data_type.as_str()],
        UANode::VariableType(n) => vec![n.data_type.as_str()],
        UANode::DataType(n) => n
            .definition
            .iter()
            .flat_map(|definition| definition.fields.iter())
            .map(|field| field.data_type.as_str())
            .collect(),
        _ => Vec::new(),
    };
    found.extend(
        data_types
            .into_iter()
            .filter_map(|raw| set.resolve_node_id(raw).ok()),
    );
    found
}

/// 階層参照の親を持つか（親側からの順方向の参照も含む）
fn has_parent(set: &NodeSet, types: &HierarchicalTypes, node_id: &NodeId) -> bool {
    set.nodes.iter().any(|node| {
        node.base().references.iter().any(|r| {
            let points_up = !r.is_forward && node.node_id() == node_id;
            let points_down = r.is_forward && &r.target == node_id;
            (points_up || points_down) && types.is_hierarchical(&r.reference_type)
        })
    })
}

/// 元の NodeSet では階層参照の親があったのに、それを失った Object・Variable を、
/// Objects フォルダの下に置く
pub(super) fn attach_orphans(original: &NodeSet, library: &ReferenceLibrary, subset: &mut NodeSet) {
    let original_types = HierarchicalTypes::new(original, library);
    let subset_types = HierarchicalTypes::new(subset, library);
    let orphans: Vec<usize> = subset
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| matches!(node, UANode::Object(_) | UANode::Variable(_)))
        .filter(|(_, node)| {
            has_parent(original, &original_types, node.node_id())
                && !has_parent(subset, &subset_types, node.node_id())
        })
        .map(|(index, _)| index)
        .collect();
    let organizes = alias_or_node_id(subset, ORGANIZES_ID);
    for index in orphans {
        subset.nodes[index].base_mut().references.insert(
            0,
            Reference {
                reference_type: organizes.clone(),
                is_forward: false,
                target: ns0(OBJECTS_FOLDER_ID),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri></NamespaceUris>
  <Aliases>
    <Alias Alias="Organizes">i=35</Alias><Alias Alias="HasComponent">i=47</Alias>
    <Alias Alias="Mode">ns=1;i=100</Alias><Alias Alias="Feeds">ns=1;i=300</Alias>
  </Aliases>
  <UADataType NodeId="ns=1;i=100" BrowseName="1:BoilerMode">
    <DisplayName>BoilerMode</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
  </UADataType>
  <UADataType NodeId="ns=1;i=110" BrowseName="1:Settings">
    <DisplayName>Settings</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference>
      <Reference ReferenceType="HasEncoding">ns=1;i=111</Reference>
    </References>
    <Definition Name="1:Settings"><Field Name="Mode" DataType="Mode"/></Definition>
  </UADataType>
  <UAObject NodeId="ns=1;i=111" BrowseName="Default Binary">
    <DisplayName>Default Binary</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=76</Reference></References>
  </UAObject>
  <UAObjectType NodeId="ns=1;i=200" BrowseName="1:DeviceType">
    <DisplayName>DeviceType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=201" BrowseName="1:Serial" ParentNodeId="ns=1;i=200" DataType="String">
    <DisplayName>Serial</DisplayName>
    <References><Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=200</Reference></References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=210" BrowseName="1:BoilerType">
    <DisplayName>BoilerType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">ns=1;i=200</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=211" BrowseName="1:Mode" ParentNodeId="ns=1;i=210" DataType="Mode">
    <DisplayName>Mode</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=210</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
    </References>
  </UAVariable>
  <UAReferenceType NodeId="ns=1;i=300" BrowseName="1:Feeds">
    <DisplayName>Feeds</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=32</Reference></References>
  </UAReferenceType>
  <UAObject NodeId="ns=1;i=400" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References><Reference ReferenceType="Organizes" IsForward="false">i=85</Reference></References>
  </UAObject>
  <UAObject NodeId="ns=1;i=401" BrowseName="1:Boiler1" ParentNodeId="ns=1;i=400">
    <DisplayName>Boiler1</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=400</Reference>
      <Reference ReferenceType="HasTypeDefinition">ns=1;i=210</Reference>
      <Reference ReferenceType="Feeds">ns=1;i=402</Reference>
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=402" BrowseName="1:Pump1" ParentNodeId="ns=1;i=400">
    <DisplayName>Pump1</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=400</Reference></References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=403" BrowseName="1:Mode" ParentNodeId="ns=1;i=401" DataType="Mode">
    <DisplayName>Mode</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=401</Reference></References>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=500" BrowseName="1:OtherType">
    <DisplayName>OtherType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
</UANodeSet>"#;

    fn set() -> NodeSet {
        crate::xml::read_nodeset(XML).unwrap()
    }

    fn id(raw: &str) -> NodeId {
        raw.parse().unwrap()
    }

    fn ids(set: &NodeSet) -> Vec<String> {
        set.nodes.iter().map(|n| n.node_id().to_string()).collect()
    }

    #[test]
    fn keeps_the_chosen_nodes_with_their_children_and_dependencies() {
        let subset = subset_nodeset(&set(), &ReferenceLibrary::default(), &[id("ns=1;i=401")]);
        // NodeSet の順に。型・上位の型とその子・DataType・参照型も残す
        assert_eq!(
            ids(&subset),
            [
                "ns=1;i=100",
                "ns=1;i=200",
                "ns=1;i=201",
                "ns=1;i=210",
                "ns=1;i=211",
                "ns=1;i=300",
                "ns=1;i=401",
                "ns=1;i=403",
            ]
        );
        assert_eq!(subset.namespace_uris, set().namespace_uris);
        assert_eq!(subset.aliases, set().aliases);
    }

    #[test]
    fn drops_references_to_nodes_left_out_and_attaches_orphans_to_objects() {
        let subset = subset_nodeset(&set(), &ReferenceLibrary::default(), &[id("ns=1;i=401")]);
        let boiler = subset.find_node(&id("ns=1;i=401")).unwrap();
        let UANode::Object(object) = boiler else {
            panic!("not an Object");
        };
        assert_eq!(object.parent_node_id, None);
        assert_eq!(
            object.base.references,
            [
                Reference {
                    reference_type: "Organizes".into(),
                    is_forward: false,
                    target: id("i=85"),
                },
                Reference {
                    reference_type: "HasTypeDefinition".into(),
                    is_forward: true,
                    target: id("ns=1;i=210"),
                },
            ]
        );
        // 子は親が残るので、そのまま
        let UANode::Variable(mode) = subset.find_node(&id("ns=1;i=403")).unwrap() else {
            panic!("not a Variable");
        };
        assert_eq!(mode.parent_node_id, Some(id("ns=1;i=401")));
        assert_eq!(mode.base.references.len(), 1);
    }

    #[test]
    fn keeps_the_encodings_and_field_types_of_data_types() {
        let subset = subset_nodeset(&set(), &ReferenceLibrary::default(), &[id("ns=1;i=110")]);
        assert_eq!(ids(&subset), ["ns=1;i=100", "ns=1;i=110", "ns=1;i=111"]);
        // Encoding は Objects フォルダの下に置かない（HasEncoding の参照先として残る）
        let encoding = subset.find_node(&id("ns=1;i=111")).unwrap();
        assert_eq!(encoding.base().references.len(), 1);
    }

    #[test]
    fn ignores_node_ids_that_are_not_in_the_nodeset() {
        let subset = subset_nodeset(
            &set(),
            &ReferenceLibrary::default(),
            &[id("ns=1;i=999"), id("ns=1;i=500")],
        );
        assert_eq!(ids(&subset), ["ns=1;i=500"]);
    }
}
