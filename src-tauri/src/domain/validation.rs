//! NodeSet の基本バリデーション

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use thiserror::Error;

use super::{NodeId, NodeSet};

/// バリデーションで検出された問題
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Error)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ValidationIssue {
    /// 同じ NodeId を持つノードが複数ある
    #[error("NodeId {node_id} is defined {count} times")]
    DuplicateNodeId { node_id: NodeId, count: usize },
    /// 参照先ノードがこの NodeSet 内に存在しない
    #[error("{node_id} has a {reference_type} reference to missing node {target}")]
    UnresolvedReference {
        node_id: NodeId,
        reference_type: String,
        target: NodeId,
    },
}

/// NodeSet を検査し、検出した問題を「重複 NodeId（初出順）→ 未解決参照（ノード・参照順）」の順で返す。
///
/// 参照先の存在チェックは、この NodeSet が 1 つ以上ノードを定義している名前空間の NodeId のみを対象とする。
/// それ以外（標準ノードセット `ns=0` や依存モデル）への参照は外部参照とみなし検査しない。
pub fn validate(set: &NodeSet) -> Vec<ValidationIssue> {
    let mut counts: HashMap<&NodeId, usize> = HashMap::new();
    let mut first_appearance: Vec<&NodeId> = Vec::new();
    for node in &set.nodes {
        let count = counts.entry(node.node_id()).or_insert(0);
        if *count == 0 {
            first_appearance.push(node.node_id());
        }
        *count += 1;
    }

    let mut issues: Vec<ValidationIssue> = first_appearance
        .into_iter()
        .filter_map(|node_id| {
            let count = counts[node_id];
            (count > 1).then(|| ValidationIssue::DuplicateNodeId {
                node_id: node_id.clone(),
                count,
            })
        })
        .collect();

    let local_namespaces: HashSet<u16> = counts.keys().map(|id| id.namespace_index).collect();
    for node in &set.nodes {
        for reference in &node.base().references {
            let target = &reference.target;
            if local_namespaces.contains(&target.namespace_index) && !counts.contains_key(target) {
                issues.push(ValidationIssue::UnresolvedReference {
                    node_id: node.node_id().clone(),
                    reference_type: reference.reference_type.clone(),
                    target: target.clone(),
                });
            }
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{NodeBase, QualifiedName, Reference, UANode, UAObject};

    fn object(id: NodeId, references: &[(&str, NodeId)]) -> UANode {
        let mut base = NodeBase::new(id, QualifiedName::new(1, "N"));
        base.references = references
            .iter()
            .map(|(reference_type, target)| Reference {
                reference_type: (*reference_type).into(),
                is_forward: true,
                target: target.clone(),
            })
            .collect();
        UANode::Object(UAObject {
            base,
            parent_node_id: None,
            event_notifier: 0,
        })
    }

    fn set(nodes: Vec<UANode>) -> NodeSet {
        NodeSet {
            nodes,
            ..NodeSet::default()
        }
    }

    fn ns1(id: u32) -> NodeId {
        NodeId::numeric(1, id)
    }

    #[test]
    fn valid_nodeset_has_no_issues() {
        let set = set(vec![
            object(ns1(1), &[("Organizes", NodeId::numeric(0, 85))]),
            object(ns1(2), &[("HasComponent", ns1(1))]),
        ]);
        assert_eq!(validate(&set), vec![]);
        assert_eq!(validate(&NodeSet::default()), vec![]);
    }

    #[test]
    fn minimal_fixture_is_valid() {
        let xml = include_str!("../../tests/fixtures/minimal_nodeset2.xml");
        let set = crate::xml::read_nodeset(xml).unwrap();
        assert_eq!(validate(&set), vec![]);
    }

    #[test]
    fn reports_each_duplicate_node_id_once_in_first_appearance_order() {
        let set = set(vec![
            object(ns1(2), &[]),
            object(ns1(1), &[]),
            object(ns1(2), &[]),
            object(ns1(3), &[]),
            object(ns1(1), &[]),
            object(ns1(2), &[]),
        ]);
        assert_eq!(
            validate(&set),
            vec![
                ValidationIssue::DuplicateNodeId {
                    node_id: ns1(2),
                    count: 3
                },
                ValidationIssue::DuplicateNodeId {
                    node_id: ns1(1),
                    count: 2
                },
            ]
        );
    }

    #[test]
    fn reports_missing_targets_in_namespaces_defined_by_the_nodeset() {
        let set = set(vec![
            object(
                ns1(1),
                &[
                    ("HasComponent", ns1(99)),
                    ("Organizes", NodeId::numeric(0, 12345)),
                    ("HasComponent", NodeId::numeric(2, 1)),
                ],
            ),
            object(ns1(2), &[("HasProperty", NodeId::string(1, "Missing"))]),
        ]);
        assert_eq!(
            validate(&set),
            vec![
                ValidationIssue::UnresolvedReference {
                    node_id: ns1(1),
                    reference_type: "HasComponent".into(),
                    target: ns1(99),
                },
                ValidationIssue::UnresolvedReference {
                    node_id: ns1(2),
                    reference_type: "HasProperty".into(),
                    target: NodeId::string(1, "Missing"),
                },
            ]
        );
    }

    #[test]
    fn checks_namespace_zero_when_the_nodeset_defines_it() {
        // 標準ノードセット自体を編集している場合は ns=0 も検査対象
        let set = set(vec![object(
            NodeId::numeric(0, 85),
            &[("Organizes", NodeId::numeric(0, 84))],
        )]);
        assert_eq!(
            validate(&set),
            vec![ValidationIssue::UnresolvedReference {
                node_id: NodeId::numeric(0, 85),
                reference_type: "Organizes".into(),
                target: NodeId::numeric(0, 84),
            }]
        );
    }

    #[test]
    fn duplicates_are_listed_before_unresolved_references() {
        let set = set(vec![
            object(ns1(1), &[("HasComponent", ns1(9))]),
            object(ns1(1), &[]),
        ]);
        let kinds: Vec<_> = validate(&set)
            .iter()
            .map(|issue| matches!(issue, ValidationIssue::DuplicateNodeId { .. }))
            .collect();
        assert_eq!(kinds, [true, false]);
    }

    #[test]
    fn issues_have_messages_and_tagged_json() {
        let duplicate = ValidationIssue::DuplicateNodeId {
            node_id: ns1(1),
            count: 2,
        };
        assert_eq!(duplicate.to_string(), "NodeId ns=1;i=1 is defined 2 times");
        assert_eq!(
            serde_json::to_value(&duplicate).unwrap(),
            serde_json::json!({"kind": "duplicateNodeId", "nodeId": "ns=1;i=1", "count": 2})
        );

        let unresolved = ValidationIssue::UnresolvedReference {
            node_id: ns1(1),
            reference_type: "HasComponent".into(),
            target: ns1(2),
        };
        assert_eq!(
            unresolved.to_string(),
            "ns=1;i=1 has a HasComponent reference to missing node ns=1;i=2"
        );
        assert_eq!(
            serde_json::to_value(&unresolved).unwrap(),
            serde_json::json!({
                "kind": "unresolvedReference",
                "nodeId": "ns=1;i=1",
                "referenceType": "HasComponent",
                "target": "ns=1;i=2"
            })
        );
    }
}
