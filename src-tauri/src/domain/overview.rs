//! 画面表示用の NodeSet 概要（IPC で Frontend に渡すペイロード）

use serde::Serialize;

use super::analog::{AnalogItems, AnalogView};
use super::design_notes::{design_notes, DesignNotes};
use super::method_arguments::read_arguments;
use super::property::Properties;
use super::state_machine::{state_machine_view, StateMachineView};
use super::type_attributes::{instance_declarations, InstanceDeclaration};
use super::validation_options::Severity;
use super::value::{value_view, ValueView};
use super::{
    build_tree_with_references, definition_kinds, validate_with, DefinitionKind, MethodArguments,
    ModelTableEntry, NodeSet, ReferenceLibrary, TreeItem, UANode, ValidationIssue,
};

/// メッセージ付きのバリデーション結果
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportedIssue {
    #[serde(flatten)]
    pub issue: ValidationIssue,
    pub message: String,
    /// 重要度（検証の設定で選ぶ。初めはエラー）
    pub severity: Severity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeSetOverview {
    pub namespace_uris: Vec<String>,
    pub models: Vec<ModelTableEntry>,
    pub nodes: Vec<UANode>,
    pub tree: Vec<TreeItem>,
    pub issues: Vec<ReportedIssue>,
    /// `nodes` と同じ並びで、Variable / VariableType の値を表示・編集できる形
    pub values: Vec<Option<ValueView>>,
    /// `nodes` と同じ並びで、Method ならその引数
    pub method_arguments: Vec<Option<MethodArguments>>,
    /// `nodes` と同じ並びで、定義を持てる DataType ならその種類
    pub definition_kinds: Vec<Option<DefinitionKind>>,
    /// `nodes` と同じ並びで、インスタンス宣言（型の下の Object・Variable・Method）ならその ModellingRule
    pub instance_declarations: Vec<Option<InstanceDeclaration>>,
    /// `nodes` と同じ並びで、アナログ値の Variable・VariableType ならその EngineeringUnits・EURange・InstrumentRange
    pub analog_items: Vec<Option<AnalogView>>,
    /// `nodes` と同じ並びで、設計書だけに書く項目（記録が無ければ None）
    pub design_notes: Vec<Option<DesignNotes>>,
    /// `nodes` と同じ並びで、ステートマシンの型ならその State と Transition
    pub state_machines: Vec<Option<StateMachineView>>,
}

impl NodeSetOverview {
    pub fn new(set: NodeSet) -> Self {
        Self::with_references(set, &ReferenceLibrary::default())
    }

    /// 参照用 NodeSet の型も使って検証した概要
    pub fn with_references(set: NodeSet, library: &ReferenceLibrary) -> Self {
        let tree = build_tree_with_references(&set, library);
        let issues = validate_with(&set, library)
            .into_iter()
            .map(|issue| ReportedIssue {
                message: issue.to_string(),
                issue,
                severity: Severity::Error,
            })
            .collect();
        let values = set
            .nodes
            .iter()
            .map(|node| value_view(&set, library, node))
            .collect();
        let properties = Properties::new(&set);
        let method_arguments = set
            .nodes
            .iter()
            .map(|node| match node {
                UANode::Method(method) => Some(read_arguments(|name| {
                    properties.find(&method.base.node_id, name)
                })),
                _ => None,
            })
            .collect();
        let definition_kinds = definition_kinds(&set);
        let instance_declarations = instance_declarations(&set, &tree);
        let analog = AnalogItems::new(&set);
        let analog_items = set.nodes.iter().map(|node| analog.view(node)).collect();
        let design_notes = set.nodes.iter().map(design_notes).collect();
        let state_machines = set
            .nodes
            .iter()
            .map(|node| state_machine_view(&set, library, node))
            .collect();
        Self {
            namespace_uris: set.namespace_uris,
            models: set.models,
            nodes: set.nodes,
            tree,
            issues,
            values,
            method_arguments,
            definition_kinds,
            instance_declarations,
            analog_items,
            design_notes,
            state_machines,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::build_tree;
    use crate::domain::type_attributes::{InstanceDeclaration, ModellingRule};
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
                severity: Severity::Error,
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
    fn exposes_the_modelling_rules_of_instance_declarations() {
        let xml = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Pump"><DisplayName>Pump</DisplayName></UAObject>
  <UAMethod NodeId="ns=1;i=2" BrowseName="1:Start">
    <DisplayName>Start</DisplayName>
    <References><Reference ReferenceType="HasModellingRule">i=80</Reference></References>
  </UAMethod>
  <UAObjectType NodeId="ns=1;i=3" BrowseName="1:PumpType">
    <DisplayName>PumpType</DisplayName>
    <References><Reference ReferenceType="HasComponent">ns=1;i=4</Reference></References>
  </UAObjectType>
  <UAObject NodeId="ns=1;i=4" BrowseName="1:Motor">
    <DisplayName>Motor</DisplayName>
    <References><Reference ReferenceType="HasProperty">ns=1;i=5</Reference></References>
  </UAObject>
  <UAVariable NodeId="ns=1;i=5" BrowseName="1:Speed" DataType="i=11"><DisplayName>Speed</DisplayName></UAVariable>
</UANodeSet>"#;
        let overview = NodeSetOverview::new(crate::xml::read_nodeset(xml).unwrap());
        let declaration = |modelling_rule| Some(InstanceDeclaration { modelling_rule });
        assert_eq!(
            overview.instance_declarations,
            [
                None,
                declaration(Some(ModellingRule::Optional)),
                None,
                // 型の下のノードは、ModellingRule が無くてもインスタンス宣言
                declaration(None),
                declaration(None),
            ]
        );
        let json = serde_json::to_value(&overview).unwrap();
        assert_eq!(
            json["instanceDeclarations"],
            serde_json::json!([null, {"modellingRule": "Optional"}, null, {}, {}])
        );
    }

    #[test]
    fn exposes_the_properties_of_analog_variables() {
        let xml = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Pump"><DisplayName>Pump</DisplayName></UAObject>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:Speed" DataType="i=11">
    <DisplayName>Speed</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">i=2368</Reference></References>
  </UAVariable>
</UANodeSet>"#;
        let overview = NodeSetOverview::new(crate::xml::read_nodeset(xml).unwrap());
        assert_eq!(overview.analog_items, [None, Some(AnalogView::default())]);
        assert_eq!(overview.design_notes, [None, None]);
        assert_eq!(overview.state_machines, [None, None]);
        let json = serde_json::to_value(&overview).unwrap();
        assert_eq!(json["analogItems"], serde_json::json!([null, {}]));
    }

    #[test]
    fn exposes_how_values_can_be_edited() {
        let xml = include_str!("../../tests/fixtures/minimal_nodeset2.xml");
        let mut set = crate::xml::read_nodeset(xml).unwrap();
        if let UANode::Variable(var) = &mut set.nodes[1] {
            var.value = Some("<uax:Double>21.5</uax:Double>".into());
        }
        let overview = NodeSetOverview::new(set);
        assert_eq!(
            overview.values,
            [
                None,
                Some(ValueView::Scalar {
                    text: "21.5".into()
                })
            ]
        );
        let json = serde_json::to_value(&overview).unwrap();
        assert_eq!(
            json["values"],
            serde_json::json!([null, { "kind": "scalar", "text": "21.5" }])
        );
    }

    #[test]
    fn uses_the_reference_types_of_reference_nodesets_for_the_tree_and_the_issues() {
        let read = |xml: &str| crate::xml::read_nodeset(xml).unwrap();
        let mut library = ReferenceLibrary::default();
        library.add(crate::domain::ReferenceNodeSet {
            name: "base.xml".into(),
            path: String::new(),
            set: read(
                r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <UAReferenceType NodeId="i=15112" BrowseName="HasGuard">
    <DisplayName>HasGuard</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=47</Reference></References>
  </UAReferenceType>
</UANodeSet>"#,
            ),
        });
        library.add(crate::domain::ReferenceNodeSet {
            name: "di.xml".into(),
            path: "/di.xml".into(),
            set: read(
                r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:di</Uri></NamespaceUris>
  <UAReferenceType NodeId="ns=1;i=6030" BrowseName="1:Protects">
    <DisplayName>Protects</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=15112</Reference></References>
  </UAReferenceType>
</UANodeSet>"#,
            ),
        });
        let set = read(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:plant</Uri><Uri>urn:di</Uri></NamespaceUris>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Pump">
    <DisplayName>Pump</DisplayName>
    <References>
      <Reference ReferenceType="ns=2;i=6030">ns=1;i=2</Reference>
      <Reference ReferenceType="ns=2;i=6030">ns=1;i=3</Reference>
      <Reference ReferenceType="HasTypeDefinition">i=58</Reference>
    </References>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Cover"><DisplayName>Cover</DisplayName></UAObject>
  <UAObject NodeId="ns=1;i=3" BrowseName="1:Cover"><DisplayName>Cover</DisplayName></UAObject>
</UANodeSet>"#,
        );

        let overview = NodeSetOverview::with_references(set, &library);
        let children: Vec<usize> = overview.tree[0].children.iter().map(|c| c.index).collect();
        assert_eq!((overview.tree.len(), children), (1, vec![1, 2]));
        assert!(overview.issues.iter().any(|reported| matches!(
            &reported.issue,
            ValidationIssue::DuplicateBrowseName { count: 2, .. }
        )));
    }
}
