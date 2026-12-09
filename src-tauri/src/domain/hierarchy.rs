//! 階層参照（HierarchicalReferences のサブタイプ）に基づくノードツリーの構築

use serde::Serialize;

use super::reference_type::is_reference_type;
use super::standard_ids::HAS_SUBTYPE_ID;
use super::{Identifier, NodeId, NodeSet};

/// 標準の階層参照型（名前, ns=0 の数値 NodeId）
pub(super) const HIERARCHICAL_REFERENCE_TYPES: [(&str, u32); 11] = [
    ("HierarchicalReferences", 33),
    ("HasChild", 34),
    ("Organizes", 35),
    ("HasEventSource", 36),
    ("Aggregates", 44),
    ("HasSubtype", 45),
    ("HasProperty", 46),
    ("HasComponent", 47),
    ("HasNotifier", 48),
    ("HasOrderedComponent", 49),
    ("HasAddIn", 17604),
];

/// ツリーの 1 要素。`index` は `NodeSet::nodes` 内の位置（NodeId 重複時も一意に参照できる）
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeItem {
    pub index: usize,
    pub children: Vec<TreeItem>,
}

/// 親から子への参照（HasSubtype を除く階層参照）か
pub(super) fn is_child_reference(set: &NodeSet, reference_type: &str) -> bool {
    is_hierarchical_reference_type(set, reference_type)
        && !is_reference_type(set, reference_type, HAS_SUBTYPE_ID)
}

/// 参照型（Alias 名・NodeId 文字列・標準参照型名）が階層参照か判定する
pub fn is_hierarchical_reference_type(set: &NodeSet, reference_type: &str) -> bool {
    match set.resolve_node_id(reference_type) {
        Ok(NodeId {
            namespace_index: 0,
            identifier: Identifier::Numeric(value),
        }) => HIERARCHICAL_REFERENCE_TYPES
            .iter()
            .any(|(_, id)| *id == value),
        Ok(_) => false,
        Err(_) => HIERARCHICAL_REFERENCE_TYPES
            .iter()
            .any(|(name, _)| *name == reference_type.trim()),
    }
}

/// NodeSet 内の階層参照からノードツリーを構築する。
///
/// - 親が NodeSet 外（例: `i=85` Objects フォルダ）またはいないノードはルートになる
/// - 複数の親を持つノードは最初に見つかった親の下にのみ置く
/// - 循環する親子関係は、循環を作る辺を無視して全ノードがちょうど 1 回現れるようにする
/// - 兄弟の順序は NodeSet 内の出現順
pub fn build_tree(set: &NodeSet) -> Vec<TreeItem> {
    let nodes = &set.nodes;
    let index_of = set.node_positions();

    let mut parent: Vec<Option<usize>> = vec![None; nodes.len()];
    for (index, node) in nodes.iter().enumerate() {
        for reference in &node.base().references {
            if !is_hierarchical_reference_type(set, &reference.reference_type) {
                continue;
            }
            let Some(&other) = index_of.get(&reference.target) else {
                continue;
            };
            let (p, c) = if reference.is_forward {
                (index, other)
            } else {
                (other, index)
            };
            if parent[c].is_none() && !is_ancestor_or_self(&parent, c, p) {
                parent[c] = Some(p);
            }
        }
    }

    let mut children: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for (child, p) in parent.iter().enumerate() {
        if let Some(p) = p {
            children[*p].push(child);
        }
    }
    (0..nodes.len())
        .filter(|&index| parent[index].is_none())
        .map(|index| subtree(index, &children))
        .collect()
}

/// `candidate` が `node` 自身またはその祖先か（親子関係は常に森なので必ず停止する）
fn is_ancestor_or_self(parent: &[Option<usize>], candidate: usize, node: usize) -> bool {
    let mut current = Some(node);
    while let Some(index) = current {
        if index == candidate {
            return true;
        }
        current = parent[index];
    }
    false
}

fn subtree(index: usize, children: &[Vec<usize>]) -> TreeItem {
    TreeItem {
        index,
        children: children[index]
            .iter()
            .map(|&child| subtree(child, children))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Alias, NodeBase, NodeId, QualifiedName, Reference, UANode, UAObject};

    fn node(id: u32, references: &[(&str, bool, NodeId)]) -> UANode {
        let mut base = NodeBase::new(NodeId::numeric(1, id), QualifiedName::new(1, "N"));
        base.references = references
            .iter()
            .map(|(reference_type, is_forward, target)| Reference {
                reference_type: (*reference_type).into(),
                is_forward: *is_forward,
                target: target.clone(),
            })
            .collect();
        UANode::Object(UAObject {
            base,
            parent_node_id: None,
            event_notifier: 0,
        })
    }

    fn ns1(id: u32) -> NodeId {
        NodeId::numeric(1, id)
    }

    fn leaf(index: usize) -> TreeItem {
        TreeItem {
            index,
            children: vec![],
        }
    }

    fn branch(index: usize, children: Vec<TreeItem>) -> TreeItem {
        TreeItem { index, children }
    }

    fn set_with(nodes: Vec<UANode>) -> NodeSet {
        NodeSet {
            nodes,
            ..NodeSet::default()
        }
    }

    #[test]
    fn child_references_are_hierarchical_but_not_subtypes() {
        let set = NodeSet::default();
        for child in ["HasComponent", "HasProperty", "Organizes", "i=47"] {
            assert!(is_child_reference(&set, child), "{child}");
        }
        for other in ["HasSubtype", "i=45", "HasTypeDefinition", "i=40"] {
            assert!(!is_child_reference(&set, other), "{other}");
        }
    }

    #[test]
    fn puts_add_ins_under_the_node_they_are_added_to() {
        let set = set_with(vec![
            node(1, &[("HasAddIn", true, ns1(2))]),
            node(2, &[]),
            node(3, &[("i=17604", false, ns1(1))]),
        ]);
        assert!(is_hierarchical_reference_type(&set, "HasAddIn"));
        assert!(is_hierarchical_reference_type(&set, "i=17604"));
        assert_eq!(build_tree(&set), vec![branch(0, vec![leaf(1), leaf(2)])]);
    }

    #[test]
    fn recognizes_standard_hierarchical_reference_types_by_name_id_and_alias() {
        let set = NodeSet {
            aliases: vec![
                Alias {
                    alias: "Comp".into(),
                    node_id: NodeId::numeric(0, 47),
                },
                Alias {
                    alias: "HasTypeDefinition".into(),
                    node_id: NodeId::numeric(0, 40),
                },
            ],
            ..NodeSet::default()
        };
        for hierarchical in [
            "HierarchicalReferences",
            "HasChild",
            "Organizes",
            "HasEventSource",
            "Aggregates",
            "HasSubtype",
            "HasProperty",
            "HasComponent",
            "HasNotifier",
            "HasOrderedComponent",
            "i=35",
            "i=49",
            "Comp",
        ] {
            assert!(
                is_hierarchical_reference_type(&set, hierarchical),
                "{hierarchical}"
            );
        }
        for other in [
            "HasTypeDefinition",
            "HasModellingRule",
            "i=40",
            "ns=1;i=35",
            "ns=1;s=Organizes",
            "GeneratesEvent",
        ] {
            assert!(!is_hierarchical_reference_type(&set, other), "{other}");
        }
    }

    #[test]
    fn builds_tree_from_forward_and_inverse_references() {
        let set = set_with(vec![
            // 0: ルート（親は NodeSet 外の Objects フォルダ）
            node(1, &[("Organizes", false, NodeId::numeric(0, 85))]),
            // 1, 2: 逆方向参照で 0 を親として指す
            node(2, &[("HasComponent", false, ns1(1))]),
            node(3, &[("HasProperty", false, ns1(1))]),
            // 3: 順方向参照で 4 を子に持つ
            node(4, &[("Organizes", true, ns1(5))]),
            node(5, &[]),
            // 5: 非階層参照のみ → ルート
            node(6, &[("HasTypeDefinition", true, ns1(1))]),
        ]);
        assert_eq!(
            build_tree(&set),
            vec![
                branch(0, vec![leaf(1), leaf(2)]),
                branch(3, vec![leaf(4)]),
                leaf(5),
            ]
        );
    }

    #[test]
    fn places_node_with_multiple_parents_under_first_found_parent_only() {
        let set = set_with(vec![
            node(1, &[("HasComponent", true, ns1(3))]),
            node(2, &[("Organizes", true, ns1(3))]),
            node(3, &[]),
        ]);
        assert_eq!(build_tree(&set), vec![branch(0, vec![leaf(2)]), leaf(1)]);
    }

    #[test]
    fn ignores_edges_that_would_create_cycles_and_self_references() {
        let set = set_with(vec![
            node(
                1,
                &[("HasComponent", true, ns1(2)), ("Organizes", true, ns1(1))],
            ),
            node(2, &[("HasComponent", true, ns1(3))]),
            // 3 → 1 は循環になるため無視
            node(3, &[("HasComponent", true, ns1(1))]),
        ]);
        assert_eq!(
            build_tree(&set),
            vec![branch(0, vec![branch(1, vec![leaf(2)])])]
        );
    }

    #[test]
    fn keeps_duplicate_node_ids_as_separate_items() {
        let set = set_with(vec![
            node(1, &[]),
            node(1, &[]),
            node(2, &[("HasComponent", false, ns1(1))]),
        ]);
        // 参照先 NodeId は最初に定義されたノードに解決される
        assert_eq!(build_tree(&set), vec![branch(0, vec![leaf(2)]), leaf(1)]);
    }

    #[test]
    fn builds_tree_for_minimal_fixture() {
        let xml = include_str!("../../tests/fixtures/minimal_nodeset2.xml");
        let set = crate::xml::read_nodeset(xml).unwrap();
        assert_eq!(build_tree(&set), vec![branch(0, vec![leaf(1)])]);
        assert_eq!(build_tree(&NodeSet::default()), vec![]);
    }

    #[test]
    fn serializes_as_camel_case_json() {
        let json = serde_json::to_value(branch(0, vec![leaf(1)])).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"index": 0, "children": [{"index": 1, "children": []}]})
        );
    }
}
