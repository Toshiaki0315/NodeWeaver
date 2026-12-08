//! 選択ノードを中心とした参照関係グラフ

use std::collections::HashSet;

use serde::Serialize;

use super::hierarchy::HIERARCHICAL_REFERENCE_TYPES;
use super::{Identifier, NodeClass, NodeId, NodeSet, UANode};

/// 階層参照以外の標準参照型（名前, ns=0 の数値 NodeId）
pub(super) const OTHER_REFERENCE_TYPES: [(&str, u32); 9] = [
    ("References", 31),
    ("NonHierarchicalReferences", 32),
    ("HasModellingRule", 37),
    ("HasEncoding", 38),
    ("HasDescription", 39),
    ("HasTypeDefinition", 40),
    ("GeneratesEvent", 41),
    ("AlwaysGeneratesEvent", 3065),
    ("HasInterface", 17603),
];

/// 参照先として頻出する標準ノード（名前, ns=0 の数値 NodeId）
const STANDARD_NODES: [(&str, u32); 15] = [
    ("Structure", 22),
    ("BaseDataType", 24),
    ("Enumeration", 29),
    ("BaseObjectType", 58),
    ("FolderType", 61),
    ("BaseVariableType", 62),
    ("BaseDataVariableType", 63),
    ("PropertyType", 68),
    ("Mandatory", 78),
    ("Optional", 80),
    ("Root", 84),
    ("Objects", 85),
    ("Types", 86),
    ("Views", 87),
    ("BaseInterfaceType", 17602),
];

/// ns=0 の数値 NodeId を名前表から引く
fn standard_name(table: &[(&'static str, u32)], node_id: &NodeId) -> Option<&'static str> {
    match node_id {
        NodeId {
            namespace_index: 0,
            identifier: Identifier::Numeric(value),
        } => table
            .iter()
            .find(|(_, id)| id == value)
            .map(|(name, _)| *name),
        _ => None,
    }
}

/// 名前の分かる標準ノード・標準参照型（ns=0）なら、その名前
pub(super) fn standard_node_name(node_id: &NodeId) -> Option<&'static str> {
    standard_name(&STANDARD_NODES, node_id)
        .or_else(|| standard_name(&HIERARCHICAL_REFERENCE_TYPES, node_id))
        .or_else(|| standard_name(&OTHER_REFERENCE_TYPES, node_id))
}

/// グラフ上のノード。`node_class` が `None` のものは NodeSet 外（標準ノードセットや依存モデル）のノード
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphNode {
    pub node_id: NodeId,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_class: Option<NodeClass>,
    pub is_center: bool,
}

/// 順方向（source → target）にそろえた参照
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphEdge {
    pub source: NodeId,
    pub target: NodeId,
    /// 参照型名（標準参照型の数値 NodeId は名前に変換する）
    pub reference_type: String,
}

/// 関係図に描く隣接ノードの最大数（参照の多いノードでも図が重くならないように）
pub const MAX_GRAPH_NEIGHBORS: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReferenceGraph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    /// 多すぎて描かなかった隣接ノードの数
    pub omitted: usize,
}

/// `center` に直接つながる参照（`center` 自身が持つ参照と、他ノードから `center` への参照）のグラフを作る。
///
/// - 逆方向参照は向きを反転して順方向の辺にする
/// - 両端のノードに重複して記録された同じ参照は 1 本の辺にまとめる
/// - ノードの並びは中心 → 出現順の隣接ノード
/// - 隣接ノードは先頭から `MAX_GRAPH_NEIGHBORS` 個までにし、残りの数を `omitted` に入れる
///
/// `center` が NodeSet に存在しない場合は `None`。
pub fn reference_graph(
    set: &NodeSet,
    center: &NodeId,
    external: &[UANode],
) -> Option<ReferenceGraph> {
    let center_node = set.find_node(center)?;
    let mut edges: Vec<GraphEdge> = Vec::new();
    let mut seen: HashSet<GraphEdge> = HashSet::new();
    let mut push = |source: &NodeId, target: &NodeId, reference_type: &str| {
        let edge = GraphEdge {
            source: source.clone(),
            target: target.clone(),
            reference_type: reference_type_name(reference_type),
        };
        if seen.insert(edge.clone()) {
            edges.push(edge);
        }
    };

    for reference in &center_node.base().references {
        if reference.is_forward {
            push(center, &reference.target, &reference.reference_type);
        } else {
            push(&reference.target, center, &reference.reference_type);
        }
    }
    for node in set.nodes.iter().filter(|n| n.node_id() != center) {
        for reference in node
            .base()
            .references
            .iter()
            .filter(|r| &r.target == center)
        {
            if reference.is_forward {
                push(node.node_id(), center, &reference.reference_type);
            } else {
                push(center, node.node_id(), &reference.reference_type);
            }
        }
    }

    let mut neighbors: Vec<&NodeId> = Vec::new();
    let mut known: HashSet<&NodeId> = HashSet::from([center]);
    for edge in &edges {
        for node_id in [&edge.source, &edge.target] {
            if known.insert(node_id) {
                neighbors.push(node_id);
            }
        }
    }
    let omitted = neighbors.len().saturating_sub(MAX_GRAPH_NEIGHBORS);
    neighbors.truncate(MAX_GRAPH_NEIGHBORS);
    let shown: HashSet<&NodeId> = neighbors.iter().copied().chain([center]).collect();
    let nodes = std::iter::once(graph_node(set, external, center, true))
        .chain(
            neighbors
                .iter()
                .map(|node_id| graph_node(set, external, node_id, false)),
        )
        .collect();
    let edges = edges
        .iter()
        .filter(|edge| shown.contains(&edge.source) && shown.contains(&edge.target))
        .cloned()
        .collect();
    Some(ReferenceGraph {
        nodes,
        edges,
        omitted,
    })
}

/// グラフのノード。NodeSet 外のノードは参照用 NodeSet の型（`external`）か標準ノードの名前で表す
fn graph_node(set: &NodeSet, external: &[UANode], node_id: &NodeId, is_center: bool) -> GraphNode {
    let (label, node_class) = match set.find_node(node_id) {
        Some(node) => (node_label(node), Some(node.node_class())),
        None => (
            external
                .iter()
                .find(|node| node.node_id() == node_id)
                .map(node_label)
                .or_else(|| standard_name(&STANDARD_NODES, node_id).map(String::from))
                .unwrap_or_else(|| node_id.to_string()),
            None,
        ),
    };
    GraphNode {
        node_id: node_id.clone(),
        label,
        node_class,
        is_center,
    }
}

/// DisplayName、空なら BrowseName
pub(super) fn node_label(node: &UANode) -> String {
    let base = node.base();
    if base.display_name.text.is_empty() {
        base.browse_name.to_string()
    } else {
        base.display_name.text.clone()
    }
}

/// 参照型の表示名（標準参照型の NodeId なら名前、それ以外は表記のまま）
pub fn reference_type_name(reference_type: &str) -> String {
    NodeId::parse(reference_type)
        .ok()
        .and_then(|id| {
            standard_name(&HIERARCHICAL_REFERENCE_TYPES, &id)
                .or_else(|| standard_name(&OTHER_REFERENCE_TYPES, &id))
        })
        .map_or_else(|| reference_type.to_string(), String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{NodeBase, QualifiedName, Reference, UANode, UAObject, UAVariable};

    fn object(id: u32, name: &str, references: Vec<Reference>) -> UANode {
        let mut base = NodeBase::new(NodeId::numeric(1, id), QualifiedName::new(1, name));
        base.references = references;
        UANode::Object(UAObject {
            base,
            parent_node_id: None,
            event_notifier: 0,
        })
    }

    fn variable(id: u32, name: &str, references: Vec<Reference>) -> UANode {
        let mut base = NodeBase::new(NodeId::numeric(1, id), QualifiedName::new(1, name));
        base.references = references;
        UANode::Variable(UAVariable {
            base,
            parent_node_id: None,
            data_type: "i=24".into(),
            value_rank: -1,
            array_dimensions: None,
            access_level: 1,
            user_access_level: 1,
            historizing: false,
            minimum_sampling_interval: None,
            value: None,
        })
    }

    fn r(reference_type: &str, is_forward: bool, target: NodeId) -> Reference {
        Reference {
            reference_type: reference_type.into(),
            is_forward,
            target,
        }
    }

    fn ns1(id: u32) -> NodeId {
        NodeId::numeric(1, id)
    }

    fn edge(source: NodeId, target: NodeId, reference_type: &str) -> GraphEdge {
        GraphEdge {
            source,
            target,
            reference_type: reference_type.into(),
        }
    }

    fn set_with(nodes: Vec<UANode>) -> NodeSet {
        NodeSet {
            nodes,
            ..NodeSet::default()
        }
    }

    #[test]
    fn collects_references_in_both_directions_around_center() {
        let set = set_with(vec![
            object(
                1,
                "Device",
                vec![
                    r("Organizes", false, NodeId::numeric(0, 85)),
                    r("HasTypeDefinition", true, NodeId::numeric(0, 58)),
                ],
            ),
            // Device を親として逆方向参照で指す子
            variable(2, "Temperature", vec![r("HasComponent", false, ns1(1))]),
            // Device を順方向参照で指すノード
            object(3, "Folder", vec![r("Organizes", true, ns1(1))]),
            // 無関係なノード
            object(4, "Other", vec![r("Organizes", true, ns1(3))]),
        ]);

        let graph = reference_graph(&set, &ns1(1), &[]).unwrap();
        assert_eq!(
            graph.edges,
            vec![
                edge(NodeId::numeric(0, 85), ns1(1), "Organizes"),
                edge(ns1(1), NodeId::numeric(0, 58), "HasTypeDefinition"),
                edge(ns1(1), ns1(2), "HasComponent"),
                edge(ns1(3), ns1(1), "Organizes"),
            ]
        );
        assert_eq!(
            graph.nodes,
            vec![
                GraphNode {
                    node_id: ns1(1),
                    label: "Device".into(),
                    node_class: Some(NodeClass::Object),
                    is_center: true,
                },
                GraphNode {
                    node_id: NodeId::numeric(0, 85),
                    label: "Objects".into(),
                    node_class: None,
                    is_center: false,
                },
                GraphNode {
                    node_id: NodeId::numeric(0, 58),
                    label: "BaseObjectType".into(),
                    node_class: None,
                    is_center: false,
                },
                GraphNode {
                    node_id: ns1(2),
                    label: "Temperature".into(),
                    node_class: Some(NodeClass::Variable),
                    is_center: false,
                },
                GraphNode {
                    node_id: ns1(3),
                    label: "Folder".into(),
                    node_class: Some(NodeClass::Object),
                    is_center: false,
                },
            ]
        );
    }

    #[test]
    fn merges_the_same_reference_recorded_on_both_ends() {
        let set = set_with(vec![
            object(1, "Parent", vec![r("HasComponent", true, ns1(2))]),
            variable(2, "Child", vec![r("i=47", false, ns1(1))]),
        ]);
        let graph = reference_graph(&set, &ns1(1), &[]).unwrap();
        assert_eq!(graph.edges, vec![edge(ns1(1), ns1(2), "HasComponent")]);
        assert_eq!(graph.nodes.len(), 2);

        let from_child = reference_graph(&set, &ns1(2), &[]).unwrap();
        assert_eq!(from_child.edges, vec![edge(ns1(1), ns1(2), "HasComponent")]);
    }

    #[test]
    fn keeps_self_references_and_unknown_external_nodes() {
        let set = set_with(vec![object(
            1,
            "Loop",
            vec![
                r("Organizes", true, ns1(1)),
                r("ns=2;i=5000", true, NodeId::numeric(2, 7)),
            ],
        )]);
        let graph = reference_graph(&set, &ns1(1), &[]).unwrap();
        assert_eq!(
            graph.edges,
            vec![
                edge(ns1(1), ns1(1), "Organizes"),
                edge(ns1(1), NodeId::numeric(2, 7), "ns=2;i=5000"),
            ]
        );
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.nodes[1].label, "ns=2;i=7");
        assert_eq!(graph.nodes[1].node_class, None);
    }

    #[test]
    fn uses_browse_name_when_display_name_is_empty() {
        let mut node = object(1, "Unnamed", vec![]);
        node.base_mut().display_name.text.clear();
        let graph = reference_graph(&set_with(vec![node]), &ns1(1), &[]).unwrap();
        assert_eq!(graph.nodes[0].label, "1:Unnamed");
        assert!(graph.edges.is_empty());
    }

    #[test]
    fn labels_nodes_of_reference_nodesets() {
        let device_type = NodeId::numeric(2, 1002);
        let set = set_with(vec![object(
            1,
            "Device",
            vec![r("HasTypeDefinition", true, device_type.clone())],
        )]);
        let mut external = object(1002, "DeviceType", vec![]);
        external.base_mut().node_id = device_type.clone();

        let graph = reference_graph(&set, &ns1(1), &[external]).unwrap();
        assert_eq!(
            graph.nodes[1],
            GraphNode {
                node_id: device_type,
                label: "DeviceType".into(),
                node_class: None,
                is_center: false,
            }
        );
    }

    #[test]
    fn returns_none_for_unknown_center() {
        assert_eq!(reference_graph(&NodeSet::default(), &ns1(1), &[]), None);
    }

    #[test]
    fn names_standard_reference_types() {
        for (raw, name) in [
            ("i=31", "References"),
            ("i=33", "HierarchicalReferences"),
            ("i=35", "Organizes"),
            ("i=37", "HasModellingRule"),
            ("i=40", "HasTypeDefinition"),
            ("i=41", "GeneratesEvent"),
            ("i=45", "HasSubtype"),
            ("i=46", "HasProperty"),
            ("i=47", "HasComponent"),
            ("HasComponent", "HasComponent"),
            ("ns=1;i=47", "ns=1;i=47"),
            ("i=99999", "i=99999"),
            ("MyAlias", "MyAlias"),
        ] {
            assert_eq!(reference_type_name(raw), name, "{raw}");
        }
    }

    #[test]
    fn serializes_as_camel_case_json() {
        let set = set_with(vec![object(
            1,
            "Device",
            vec![r("Organizes", false, NodeId::numeric(0, 85))],
        )]);
        let json = serde_json::to_value(reference_graph(&set, &ns1(1), &[]).unwrap()).unwrap();
        assert_eq!(json["nodes"][0]["nodeId"], "ns=1;i=1");
        assert_eq!(json["nodes"][0]["nodeClass"], "Object");
        assert_eq!(json["nodes"][0]["isCenter"], true);
        assert!(json["nodes"][1].get("nodeClass").is_none());
        assert_eq!(json["edges"][0]["referenceType"], "Organizes");
        assert_eq!(json["edges"][0]["source"], "i=85");
        assert_eq!(json["omitted"], 0);
    }

    #[test]
    fn shows_only_the_first_neighbors_of_a_busy_node() {
        let extra = 30;
        let mut nodes = vec![object(
            1,
            "Plant",
            vec![r("HasTypeDefinition", true, NodeId::numeric(0, 61))],
        )];
        for i in 0..(MAX_GRAPH_NEIGHBORS + extra) as u32 {
            let id = 100 + i;
            nodes.push(object(
                id,
                &format!("Device{i}"),
                vec![r("Organizes", false, ns1(1))],
            ));
        }
        let graph = reference_graph(&set_with(nodes), &ns1(1), &[]).unwrap();
        assert_eq!(graph.nodes.len(), 1 + MAX_GRAPH_NEIGHBORS);
        // FolderType も隣接ノードに数える
        assert_eq!(graph.omitted, extra + 1);
        assert_eq!(graph.nodes[1].label, "FolderType");
        assert_eq!(
            graph.nodes.last().unwrap().node_id,
            ns1(100 + MAX_GRAPH_NEIGHBORS as u32 - 2)
        );
        assert_eq!(graph.edges.len(), MAX_GRAPH_NEIGHBORS);
        assert!(graph.edges.iter().all(|edge| graph
            .nodes
            .iter()
            .any(|node| node.node_id == edge.source)
            && graph.nodes.iter().any(|node| node.node_id == edge.target)));
    }
}
