//! 画面表示用の NodeSet 概要（IPC で Frontend に渡すペイロード）

use serde::Serialize;

use super::{
    build_tree, definition_kinds, method_arguments, validate_with, DefinitionKind, MethodArguments,
    ModelTableEntry, NodeSet, ReferenceLibrary, TreeItem, UANode, ValidationIssue,
};
use crate::xml::variant::scalar_value_text;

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
    pub models: Vec<ModelTableEntry>,
    pub nodes: Vec<UANode>,
    pub tree: Vec<TreeItem>,
    pub issues: Vec<ReportedIssue>,
    /// `nodes` と同じ並びで、Value が組み込みスカラー型ならその文字列表現
    pub scalar_values: Vec<Option<String>>,
    /// `nodes` と同じ並びで、Method ならその引数
    pub method_arguments: Vec<Option<MethodArguments>>,
    /// `nodes` と同じ並びで、定義を持てる DataType ならその種類
    pub definition_kinds: Vec<Option<DefinitionKind>>,
}

impl NodeSetOverview {
    pub fn new(set: NodeSet) -> Self {
        Self::with_references(set, &ReferenceLibrary::default())
    }

    /// 参照用 NodeSet の型も使って検証した概要
    pub fn with_references(set: NodeSet, library: &ReferenceLibrary) -> Self {
        let tree = build_tree(&set);
        let issues = validate_with(&set, library)
            .into_iter()
            .map(|issue| ReportedIssue {
                message: issue.to_string(),
                issue,
            })
            .collect();
        let scalar_values = set
            .nodes
            .iter()
            .map(|node| {
                let value = match node {
                    UANode::Variable(var) => var.value.as_deref(),
                    UANode::VariableType(var_type) => var_type.value.as_deref(),
                    _ => None,
                };
                value.and_then(scalar_value_text)
            })
            .collect();
        let method_arguments = set
            .nodes
            .iter()
            .map(|node| match node {
                UANode::Method(method) => Some(method_arguments(&set, &method.base.node_id)),
                _ => None,
            })
            .collect();
        let definition_kinds = definition_kinds(&set);
        Self {
            namespace_uris: set.namespace_uris,
            models: set.models,
            nodes: set.nodes,
            tree,
            issues,
            scalar_values,
            method_arguments,
            definition_kinds,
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
        assert_eq!(overview.models, set.models);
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
        assert_eq!(json["models"], serde_json::json!([]));
        assert_eq!(json["nodes"][0]["nodeClass"], "Object");
        assert_eq!(json["tree"][0]["index"], 0);
        assert_eq!(json["issues"][0]["kind"], "duplicateNodeId");
        assert_eq!(json["issues"][0]["nodeId"], "ns=1;i=1001");
        assert_eq!(
            json["issues"][0]["message"],
            "NodeId ns=1;i=1001 is defined 2 times"
        );
    }

    #[test]
    fn exposes_the_arguments_of_methods() {
        let xml = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Pump"><DisplayName>Pump</DisplayName></UAObject>
  <UAMethod NodeId="ns=1;i=2" BrowseName="1:Start"><DisplayName>Start</DisplayName></UAMethod>
</UANodeSet>"#;
        let overview = NodeSetOverview::new(crate::xml::read_nodeset(xml).unwrap());
        let none = MethodArguments {
            input: Some(vec![]),
            output: Some(vec![]),
        };
        assert_eq!(overview.method_arguments, [None, Some(none)]);
        let json = serde_json::to_value(&overview).unwrap();
        assert_eq!(
            json["methodArguments"],
            serde_json::json!([null, {"input": [], "output": []}])
        );
    }

    #[test]
    fn exposes_the_kinds_of_data_type_definitions() {
        let xml = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Pump"><DisplayName>Pump</DisplayName></UAObject>
  <UADataType NodeId="ns=1;i=2" BrowseName="1:ModeEnum">
    <DisplayName>ModeEnum</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
  </UADataType>
</UANodeSet>"#;
        let overview = NodeSetOverview::new(crate::xml::read_nodeset(xml).unwrap());
        assert_eq!(
            overview.definition_kinds,
            [None, Some(DefinitionKind::Enumeration)]
        );
        let json = serde_json::to_value(&overview).unwrap();
        assert_eq!(
            json["definitionKinds"],
            serde_json::json!([null, "enumeration"])
        );
    }

    #[test]
    fn exposes_scalar_values_as_text() {
        let xml = include_str!("../../tests/fixtures/minimal_nodeset2.xml");
        let mut set = crate::xml::read_nodeset(xml).unwrap();
        if let UANode::Variable(var) = &mut set.nodes[1] {
            var.value = Some("<uax:Double>21.5</uax:Double>".into());
        }
        let overview = NodeSetOverview::new(set);
        assert_eq!(overview.scalar_values, [None, Some("21.5".to_string())]);
        let json = serde_json::to_value(&overview).unwrap();
        assert_eq!(json["scalarValues"], serde_json::json!([null, "21.5"]));
    }
}
