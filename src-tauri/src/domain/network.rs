//! 編集中の NodeSet と参照用 NodeSet をまとめた、ノードと参照のネットワーク図のデータ。
//! 複数の NodeSet をまたいでもノードを取り違えないように、ノードは名前空間 URI で識別する

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::graph::{reference_type_name, OTHER_REFERENCE_TYPES};
use super::hierarchy::{is_hierarchical_reference_type, HIERARCHICAL_REFERENCE_TYPES};
use super::instantiate::supertype;
use super::references::ReferenceLibrary;
use super::{Identifier, NodeClass, NodeId, NodeSet, OPC_UA_NAMESPACE_URI};

/// Root フォルダ
const ROOT_FOLDER_ID: u32 = 84;
/// 参照型の上位の型をたどる回数の上限（循環した継承で止まらなくならないように）
const MAX_DEPTH: usize = 32;

/// ネットワーク図のノード
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkNode {
    /// 名前空間 URI で修飾した ID（`<名前空間 URI>::i=1001`）
    pub id: String,
    /// 編集中の NodeSet の名前空間番号での NodeId（その名前空間が無ければ None）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_id: Option<NodeId>,
    pub browse_name: String,
    pub display_name: String,
    pub node_class: NodeClass,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// 編集中の NodeSet のノードか（参照用 NodeSet のノードなら false）
    pub own: bool,
}

/// 順方向（source → target）にそろえた参照
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkEdge {
    pub source: String,
    pub target: String,
    /// 参照型の名前
    pub reference_type: String,
    /// 階層参照か（図では親子として折り畳む）
    pub hierarchical: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkGraph {
    /// 名前空間 URI（基本モデル、編集中の NodeSet、参照用 NodeSet の順）
    pub namespaces: Vec<String>,
    pub nodes: Vec<NetworkNode>,
    pub edges: Vec<NetworkEdge>,
    /// 最初に表示するノード。Root フォルダ（i=84）があればそれだけ、無ければ階層参照の親が無いノード
    pub roots: Vec<String>,
    /// 相手のノードがどの NodeSet にも無くて、図に出せない参照の数
    pub unresolved: usize,
}

/// 編集中の NodeSet `set` と参照用 NodeSet `library` のノードと参照
pub fn network_graph(set: &NodeSet, library: &ReferenceLibrary) -> NetworkGraph {
    let mut graph = NetworkGraph {
        namespaces: vec![OPC_UA_NAMESPACE_URI.to_string()],
        ..NetworkGraph::default()
    };
    // 編集中の NodeSet を先にして、同じ ID のノードはそちらを使う
    let sources: Vec<&NodeSet> = std::iter::once(set)
        .chain(library.nodesets().iter().map(|loaded| &loaded.set))
        .collect();
    let mut known: HashSet<String> = HashSet::new();
    for (position, source) in sources.iter().enumerate() {
        for uri in &source.namespace_uris {
            if !graph.namespaces.contains(uri) {
                graph.namespaces.push(uri.clone());
            }
        }
        for node in &source.nodes {
            let base = node.base();
            let id = qualified(source, &base.node_id);
            if !known.insert(id.clone()) {
                continue;
            }
            graph.nodes.push(NetworkNode {
                id,
                node_id: local_node_id(set, source, &base.node_id),
                browse_name: base.browse_name.name.clone(),
                display_name: match base.display_name.text.as_str() {
                    "" => base.browse_name.name.clone(),
                    text => text.to_string(),
                },
                node_class: node.node_class(),
                description: base
                    .description
                    .as_ref()
                    .map(|description| description.text.clone())
                    .filter(|text| !text.is_empty()),
                own: position == 0,
            });
        }
    }

    let mut seen: HashSet<NetworkEdge> = HashSet::new();
    let mut unresolved: HashSet<NetworkEdge> = HashSet::new();
    for source in &sources {
        let mut reference_types: HashMap<&str, (String, bool)> = HashMap::new();
        for node in &source.nodes {
            let base = node.base();
            let this = qualified(source, &base.node_id);
            for reference in &base.references {
                let (name, hierarchical) = reference_types
                    .entry(reference.reference_type.as_str())
                    .or_insert_with(|| reference_type(source, &reference.reference_type))
                    .clone();
                let other = qualified(source, &reference.target);
                let (from, to) = if reference.is_forward {
                    (this.clone(), other)
                } else {
                    (other, this.clone())
                };
                let edge = NetworkEdge {
                    source: from,
                    target: to,
                    reference_type: name,
                    hierarchical,
                };
                if !known.contains(&edge.source) || !known.contains(&edge.target) {
                    unresolved.insert(edge);
                } else if seen.insert(edge.clone()) {
                    graph.edges.push(edge);
                }
            }
        }
    }
    graph.unresolved = unresolved.len();
    graph.roots = roots(&graph);
    graph
}

/// 最初に表示するノード
fn roots(graph: &NetworkGraph) -> Vec<String> {
    let root_folder = format!("{OPC_UA_NAMESPACE_URI}::i={ROOT_FOLDER_ID}");
    if graph.nodes.iter().any(|node| node.id == root_folder) {
        return vec![root_folder];
    }
    let children: HashSet<&str> = graph
        .edges
        .iter()
        .filter(|edge| edge.hierarchical)
        .map(|edge| edge.target.as_str())
        .collect();
    graph
        .nodes
        .iter()
        .filter(|node| !children.contains(node.id.as_str()))
        .map(|node| node.id.clone())
        .collect()
}

/// `set` の名前空間番号の URI（NamespaceUris に無ければ "ns=番号"）
fn namespace_uri(set: &NodeSet, index: u16) -> String {
    match index {
        0 => OPC_UA_NAMESPACE_URI.to_string(),
        _ => set
            .namespace_uris
            .get(usize::from(index) - 1)
            .cloned()
            .unwrap_or_else(|| format!("ns={index}")),
    }
}

/// `set` の NodeId を、名前空間 URI で修飾した ID にする
fn qualified(set: &NodeSet, node_id: &NodeId) -> String {
    let local = NodeId {
        namespace_index: 0,
        identifier: node_id.identifier.clone(),
    };
    format!("{}::{local}", namespace_uri(set, node_id.namespace_index))
}

/// `source` の NodeId を、編集中の NodeSet `set` の名前空間番号に直す
fn local_node_id(set: &NodeSet, source: &NodeSet, node_id: &NodeId) -> Option<NodeId> {
    let namespace_index = match node_id.namespace_index {
        0 => 0,
        index => {
            let uri = namespace_uri(source, index);
            let position = set.namespace_uris.iter().position(|known| *known == uri)?;
            u16::try_from(position + 1).ok()?
        }
    };
    Some(NodeId {
        namespace_index,
        identifier: node_id.identifier.clone(),
    })
}

fn standard(table: &[(&str, u32)], node_id: &NodeId) -> bool {
    matches!(node_id, NodeId { namespace_index: 0, identifier: Identifier::Numeric(id) }
        if table.iter().any(|(_, known)| known == id))
}

/// 参照型（Alias 名・NodeId 文字列）の名前と、階層参照かどうか。
/// 標準の参照型でなければ、`set` にある参照型のノードの BrowseName と上位の型から決める
fn reference_type(set: &NodeSet, reference_type: &str) -> (String, bool) {
    let Ok(node_id) = set.resolve_node_id(reference_type) else {
        return (
            reference_type.trim().to_string(),
            is_hierarchical_reference_type(set, reference_type),
        );
    };
    let name = match set.find_node(&node_id) {
        Some(node) => node.base().browse_name.name.clone(),
        None => reference_type_name(&node_id.to_string()),
    };
    let mut current = node_id;
    for _ in 0..MAX_DEPTH {
        if standard(&HIERARCHICAL_REFERENCE_TYPES, &current) {
            return (name, true);
        }
        if standard(&OTHER_REFERENCE_TYPES, &current) {
            break;
        }
        let Some(parent) = supertype(set, &current) else {
            break;
        };
        current = parent;
    }
    (name, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::references::ReferenceNodeSet;
    use crate::xml::read_nodeset;

    const UA: &str = "http://opcfoundation.org/UA/";

    const BASE: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <Aliases><Alias Alias="Organizes">i=35</Alias></Aliases>
  <UAObject NodeId="i=84" BrowseName="Root">
    <DisplayName>Root</DisplayName>
    <Description>The root of the server address space.</Description>
    <References><Reference ReferenceType="Organizes">i=85</Reference></References>
  </UAObject>
  <UAObject NodeId="i=85" BrowseName="Objects">
    <DisplayName>Objects</DisplayName>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=84</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=61</Reference>
    </References>
  </UAObject>
  <UAObjectType NodeId="i=61" BrowseName="FolderType"><DisplayName>FolderType</DisplayName></UAObjectType>
  <UAReferenceType NodeId="i=47" BrowseName="HasComponent"><DisplayName>HasComponent</DisplayName></UAReferenceType>
</UANodeSet>"#;

    const OTHER: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:other</Uri></NamespaceUris>
  <UAObjectType NodeId="ns=1;i=5" BrowseName="1:DeviceType">
    <DisplayName>DeviceType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
</UANodeSet>"#;

    const MODEL: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:pump</Uri><Uri>urn:other</Uri></NamespaceUris>
  <Aliases><Alias Alias="HasComponent">i=47</Alias></Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Pump">
    <DisplayName></DisplayName>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasTypeDefinition">ns=2;i=5</Reference>
      <Reference ReferenceType="HasComponent">ns=1;i=2</Reference>
      <Reference ReferenceType="ns=1;i=10">ns=1;s=Motor</Reference>
      <Reference ReferenceType="ns=1;i=11">ns=1;i=2</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=9999</Reference>
    </References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:Speed" DataType="Double">
    <DisplayName>Speed</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference></References>
  </UAVariable>
  <UAObject NodeId="ns=1;s=Motor" BrowseName="1:Motor"><DisplayName>Motor</DisplayName></UAObject>
  <UAReferenceType NodeId="ns=1;i=10" BrowseName="1:HasPart">
    <DisplayName>HasPart</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=47</Reference></References>
  </UAReferenceType>
  <UAReferenceType NodeId="ns=1;i=11" BrowseName="1:Watches">
    <DisplayName>Watches</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=32</Reference></References>
  </UAReferenceType>
  <UAObject NodeId="i=85" BrowseName="Objects"><DisplayName>Mine</DisplayName></UAObject>
</UANodeSet>"#;

    fn library() -> ReferenceLibrary {
        let mut library = ReferenceLibrary::default();
        for (name, xml) in [("base", BASE), ("other", OTHER)] {
            library.add(ReferenceNodeSet {
                name: name.into(),
                path: String::new(),
                set: read_nodeset(xml).unwrap(),
            });
        }
        library
    }

    fn edge(source: &str, reference_type: &str, target: &str, hierarchical: bool) -> NetworkEdge {
        NetworkEdge {
            source: source.into(),
            target: target.into(),
            reference_type: reference_type.into(),
            hierarchical,
        }
    }

    #[test]
    fn merges_the_nodeset_and_the_reference_nodesets_by_namespace_uri() {
        let graph = network_graph(&read_nodeset(MODEL).unwrap(), &library());
        assert_eq!(graph.namespaces, [UA, "urn:pump", "urn:other"]);
        let ids: Vec<&str> = graph.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "urn:pump::i=1",
                "urn:pump::i=2",
                "urn:pump::s=Motor",
                "urn:pump::i=10",
                "urn:pump::i=11",
                // 同じ ID のノードは、編集中の NodeSet のものを使う
                "http://opcfoundation.org/UA/::i=85",
                "http://opcfoundation.org/UA/::i=84",
                "http://opcfoundation.org/UA/::i=61",
                "http://opcfoundation.org/UA/::i=47",
                "urn:other::i=5",
            ]
        );
        let pump = &graph.nodes[0];
        // DisplayName が空なら BrowseName
        assert_eq!(pump.display_name, "Pump");
        assert_eq!(pump.browse_name, "Pump");
        assert_eq!(pump.node_class, NodeClass::Object);
        assert_eq!(pump.node_id, Some(NodeId::numeric(1, 1)));
        assert!(pump.own);
        assert_eq!(graph.nodes[5].display_name, "Mine");
        assert!(graph.nodes[5].own);
        let root = &graph.nodes[6];
        assert_eq!(
            root.description.as_deref(),
            Some("The root of the server address space.")
        );
        assert!(!root.own);
        // 参照用 NodeSet の番号（ns=1）ではなく、編集中の NodeSet の番号（ns=2）
        assert_eq!(graph.nodes[9].node_id, Some(NodeId::numeric(2, 5)));
    }

    #[test]
    fn turns_references_into_forward_edges_once() {
        let graph = network_graph(&read_nodeset(MODEL).unwrap(), &library());
        let ua = |id: &str| format!("{UA}::{id}");
        assert_eq!(
            graph.edges,
            [
                // 逆方向の参照は向きを変える
                edge(&ua("i=85"), "Organizes", "urn:pump::i=1", true),
                edge(
                    "urn:pump::i=1",
                    "HasTypeDefinition",
                    "urn:other::i=5",
                    false
                ),
                // 両端に書かれた同じ参照は 1 本
                edge("urn:pump::i=1", "HasComponent", "urn:pump::i=2", true),
                // 階層参照のサブタイプは階層参照。名前は参照型の BrowseName
                edge("urn:pump::i=1", "HasPart", "urn:pump::s=Motor", true),
                edge("urn:pump::i=1", "Watches", "urn:pump::i=2", false),
                edge(&ua("i=47"), "HasSubtype", "urn:pump::i=10", true),
                edge(&ua("i=84"), "Organizes", &ua("i=85"), true),
                edge(&ua("i=85"), "HasTypeDefinition", &ua("i=61"), false),
            ]
        );
        // i=9999、i=32、i=58 はどの NodeSet にも無い
        assert_eq!(graph.unresolved, 3);
        assert_eq!(graph.roots, [ua("i=84")]);
    }

    #[test]
    fn starts_from_the_nodes_without_a_parent_when_there_is_no_root_folder() {
        let graph = network_graph(&read_nodeset(MODEL).unwrap(), &ReferenceLibrary::default());
        assert_eq!(graph.namespaces, [UA, "urn:pump", "urn:other"]);
        assert_eq!(
            graph.roots,
            [
                "urn:pump::i=10",
                "urn:pump::i=11",
                "http://opcfoundation.org/UA/::i=85"
            ]
        );
        // 参照型の上位の型は、参照型のノード自身の参照からたどる
        assert!(graph
            .edges
            .contains(&edge("urn:pump::i=1", "HasPart", "urn:pump::s=Motor", true)));
        assert!(graph
            .edges
            .contains(&edge("urn:pump::i=1", "Watches", "urn:pump::i=2", false)));
    }

    #[test]
    fn an_empty_nodeset_has_an_empty_graph() {
        let graph = network_graph(&NodeSet::default(), &ReferenceLibrary::default());
        assert_eq!(graph.namespaces, [UA]);
        assert!(graph.nodes.is_empty() && graph.edges.is_empty() && graph.roots.is_empty());
    }
}
