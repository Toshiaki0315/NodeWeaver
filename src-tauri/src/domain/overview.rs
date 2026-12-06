//! 画面表示用の NodeSet 概要（IPC で Frontend に渡すペイロード）

use serde::Serialize;

use super::{build_tree, validate, NodeSet, TreeItem, UANode, ValidationIssue};

/// メッセージ付きのバリデーション結果
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportedIssue {
    #[serde(flatten)]
    pub issue: ValidationIssue,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeSetOverview {
    pub namespace_uris: Vec<String>,
    pub nodes: Vec<UANode>,
    pub tree: Vec<TreeItem>,
    pub issues: Vec<ReportedIssue>,
}

impl NodeSetOverview {
    pub fn new(set: NodeSet) -> Self {
        let tree = build_tree(&set);
        let issues = validate(&set)
            .into_iter()
            .map(|issue| ReportedIssue {
                message: issue.to_string(),
                issue,
            })
            .collect();
        Self {
            namespace_uris: set.namespace_uris,
            nodes: set.nodes,
            tree,
            issues,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::NodeId;

    #[test]
    fn summarizes_nodeset_with_tree_and_issues() {
        let xml = include_str!("../../tests/fixtures/minimal_nodeset2.xml");
        let mut set = crate::xml::read_nodeset(xml).unwrap();
        set.nodes.push(set.nodes[1].clone());

        let overview = NodeSetOverview::new(set.clone());
        assert_eq!(overview.namespace_uris, set.namespace_uris);
        assert_eq!(overview.nodes, set.nodes);
        assert_eq!(overview.tree, build_tree(&set));
        assert_eq!(
            overview.issues,
            vec![ReportedIssue {
                issue: ValidationIssue::DuplicateNodeId {
                    node_id: NodeId::numeric(1, 1002),
                    count: 2
                },
                message: "NodeId ns=1;i=1002 is defined 2 times".into(),
            }]
        );
    }

    #[test]
    fn serializes_issue_fields_flat_with_message() {
        let fixture = include_str!("../../tests/fixtures/minimal_nodeset2.xml");
        let nodes = crate::xml::read_nodeset(fixture).unwrap().nodes;
        let overview = NodeSetOverview::new(NodeSet {
            nodes: [nodes.clone(), nodes].concat(),
            ..NodeSet::default()
        });
        let json = serde_json::to_value(&overview).unwrap();
        assert_eq!(json["namespaceUris"], serde_json::json!([]));
        assert_eq!(json["nodes"][0]["nodeClass"], "Object");
        assert_eq!(json["tree"][0]["index"], 0);
        assert_eq!(json["issues"][0]["kind"], "duplicateNodeId");
        assert_eq!(json["issues"][0]["nodeId"], "ns=1;i=1001");
        assert_eq!(
            json["issues"][0]["message"],
            "NodeId ns=1;i=1001 is defined 2 times"
        );
    }
}
