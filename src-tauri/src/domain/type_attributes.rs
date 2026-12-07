//! ModellingRule と型の属性（IsAbstract / Symmetric / InverseName）の編集

use serde::{Deserialize, Serialize};

use super::editor::{ns0, EditError};
use super::property::is_reference_type;
use super::{Identifier, LocalizedText, NodeId, NodeSet, Reference, TreeItem, UANode};

const HAS_MODELLING_RULE_ID: u32 = 37;
const MANDATORY_ID: u32 = 78;
const OPTIONAL_ID: u32 = 80;
const OPTIONAL_PLACEHOLDER_ID: u32 = 11508;
const MANDATORY_PLACEHOLDER_ID: u32 = 11510;

/// インスタンス宣言の ModellingRule（標準の 4 種類）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModellingRule {
    Mandatory,
    Optional,
    MandatoryPlaceholder,
    OptionalPlaceholder,
}

impl ModellingRule {
    const ALL: [ModellingRule; 4] = [
        ModellingRule::Mandatory,
        ModellingRule::Optional,
        ModellingRule::MandatoryPlaceholder,
        ModellingRule::OptionalPlaceholder,
    ];

    fn id(self) -> u32 {
        match self {
            ModellingRule::Mandatory => MANDATORY_ID,
            ModellingRule::Optional => OPTIONAL_ID,
            ModellingRule::MandatoryPlaceholder => MANDATORY_PLACEHOLDER_ID,
            ModellingRule::OptionalPlaceholder => OPTIONAL_PLACEHOLDER_ID,
        }
    }

    /// 名前（大文字・小文字は問わない）から
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|rule| format!("{rule:?}").eq_ignore_ascii_case(name))
    }

    fn from_node_id(node_id: &NodeId) -> Option<Self> {
        match (node_id.namespace_index, &node_id.identifier) {
            (0, Identifier::Numeric(value)) => {
                Self::ALL.into_iter().find(|rule| rule.id() == *value)
            }
            _ => None,
        }
    }
}

fn is_modelling_rule_reference(set: &NodeSet, reference: &Reference) -> bool {
    reference.is_forward && is_reference_type(set, &reference.reference_type, HAS_MODELLING_RULE_ID)
}

/// ノードの ModellingRule（標準の 4 種類のどれでもなければ None）
pub fn modelling_rule(set: &NodeSet, node: &UANode) -> Option<ModellingRule> {
    node.base()
        .references
        .iter()
        .filter(|r| is_modelling_rule_reference(set, r))
        .find_map(|r| ModellingRule::from_node_id(&r.target))
}

/// インスタンス宣言（型の下に置かれた Object・Variable・Method）と、その ModellingRule
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceDeclaration {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modelling_rule: Option<ModellingRule>,
}

/// `set.nodes` と同じ並びで、インスタンス宣言ならその ModellingRule。
/// ModellingRule を持つノードと、ツリーで ObjectType・VariableType の下にあるノードをインスタンス宣言とする
pub fn instance_declarations(set: &NodeSet, tree: &[TreeItem]) -> Vec<Option<InstanceDeclaration>> {
    fn mark_under_type(set: &NodeSet, items: &[TreeItem], under_type: bool, marks: &mut [bool]) {
        for item in items {
            marks[item.index] |= under_type;
            let is_type = matches!(
                set.nodes[item.index],
                UANode::ObjectType(_) | UANode::VariableType(_)
            );
            mark_under_type(set, &item.children, under_type || is_type, marks);
        }
    }
    let mut under_type = vec![false; set.nodes.len()];
    mark_under_type(set, tree, false, &mut under_type);
    set.nodes
        .iter()
        .zip(under_type)
        .map(|(node, under_type)| {
            if !matches!(
                node,
                UANode::Object(_) | UANode::Variable(_) | UANode::Method(_)
            ) {
                return None;
            }
            let modelling_rule = modelling_rule(set, node);
            (under_type || modelling_rule.is_some())
                .then_some(InstanceDeclaration { modelling_rule })
        })
        .collect()
}

/// HasModellingRule の書き方。ノードの今の参照・Alias の表記に合わせ、無ければ NodeId で書く
fn modelling_rule_notation(set: &NodeSet, node: &UANode) -> String {
    node.base()
        .references
        .iter()
        .find(|r| is_modelling_rule_reference(set, r))
        .map(|r| r.reference_type.clone())
        .or_else(|| {
            set.aliases
                .iter()
                .find(|alias| alias.node_id == ns0(HAS_MODELLING_RULE_ID))
                .map(|alias| alias.alias.clone())
        })
        .unwrap_or_else(|| ns0(HAS_MODELLING_RULE_ID).to_string())
}

/// Object・Variable・Method の ModellingRule を置き換える。`None` なら取り除く
pub(super) fn set_modelling_rule(
    set: &mut NodeSet,
    node_id: &NodeId,
    rule: Option<ModellingRule>,
) -> Result<(), EditError> {
    let index = set
        .nodes
        .iter()
        .position(|n| n.node_id() == node_id)
        .ok_or_else(|| EditError::NodeNotFound(node_id.clone()))?;
    if !matches!(
        set.nodes[index],
        UANode::Object(_) | UANode::Variable(_) | UANode::Method(_)
    ) {
        return Err(EditError::NoModellingRule(node_id.clone()));
    }
    let notation = modelling_rule_notation(set, &set.nodes[index]);
    let keep: Vec<bool> = set.nodes[index]
        .base()
        .references
        .iter()
        .map(|r| !is_modelling_rule_reference(set, r))
        .collect();
    let references = &mut set.nodes[index].base_mut().references;
    let mut keep = keep.into_iter();
    references.retain(|_| keep.next().unwrap_or(true));
    if let Some(rule) = rule {
        references.push(Reference {
            reference_type: notation,
            is_forward: true,
            target: ns0(rule.id()),
        });
    }
    Ok(())
}

/// 型の属性
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TypeAttributes {
    pub is_abstract: bool,
    /// ReferenceType だけが持つ属性（ほかの型では無視する）
    pub symmetric: bool,
    pub inverse_name: Option<LocalizedText>,
}

/// ObjectType・VariableType・DataType の IsAbstract と、ReferenceType の Symmetric・InverseName を更新する
pub(super) fn update_type_attributes(
    set: &mut NodeSet,
    node_id: &NodeId,
    attributes: TypeAttributes,
) -> Result<(), EditError> {
    let node = set
        .nodes
        .iter_mut()
        .find(|n| n.node_id() == node_id)
        .ok_or_else(|| EditError::NodeNotFound(node_id.clone()))?;
    match node {
        UANode::ObjectType(n) => n.is_abstract = attributes.is_abstract,
        UANode::VariableType(n) => n.is_abstract = attributes.is_abstract,
        UANode::DataType(n) => n.is_abstract = attributes.is_abstract,
        UANode::ReferenceType(n) => {
            let inverse_name = attributes
                .inverse_name
                .filter(|name| !name.text.trim().is_empty());
            if attributes.symmetric && inverse_name.is_some() {
                return Err(EditError::SymmetricWithInverseName(node_id.clone()));
            }
            n.is_abstract = attributes.is_abstract;
            n.symmetric = attributes.symmetric;
            if inverse_name.is_none() {
                n.additional_inverse_names.clear();
            }
            n.inverse_name = inverse_name;
        }
        _ => return Err(EditError::NotATypeNode(node_id.clone())),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Edit, NodeSetEditor, UAReferenceType};

    const XML: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:pump</Uri></NamespaceUris>
  <Aliases><Alias Alias="HasComponent">i=47</Alias></Aliases>
  <UAObjectType NodeId="ns=1;i=1" BrowseName="1:PumpType">
    <DisplayName>PumpType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:Speed" ParentNodeId="ns=1;i=1" DataType="i=11">
    <DisplayName>Speed</DisplayName>
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference>
      <Reference ReferenceType="i=37">i=78</Reference>
    </References>
  </UAVariable>
  <UAObject NodeId="ns=1;i=3" BrowseName="1:Motor" ParentNodeId="ns=1;i=1">
    <DisplayName>Motor</DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference></References>
  </UAObject>
  <UAReferenceType NodeId="ns=1;i=4" BrowseName="1:Feeds">
    <DisplayName>Feeds</DisplayName>
    <InverseName>FedBy</InverseName>
    <InverseName Locale="ja">供給元</InverseName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=32</Reference></References>
  </UAReferenceType>
  <UADataType NodeId="ns=1;i=5" BrowseName="1:PumpMode">
    <DisplayName>PumpMode</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=29</Reference></References>
  </UADataType>
  <UAVariableType NodeId="ns=1;i=6" BrowseName="1:SpeedType" DataType="i=11">
    <DisplayName>SpeedType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=63</Reference></References>
  </UAVariableType>
</UANodeSet>"#;

    fn editor() -> NodeSetEditor {
        NodeSetEditor::new(crate::xml::read_nodeset(XML).unwrap())
    }

    fn id(raw: &str) -> NodeId {
        raw.parse().unwrap()
    }

    fn rule_of(editor: &NodeSetEditor, raw: &str) -> Option<ModellingRule> {
        let set = editor.set();
        modelling_rule(set, set.find_node(&id(raw)).unwrap())
    }

    fn rule_references(editor: &NodeSetEditor, raw: &str) -> Vec<Reference> {
        let set = editor.set();
        set.find_node(&id(raw))
            .unwrap()
            .base()
            .references
            .iter()
            .filter(|r| is_modelling_rule_reference(set, r))
            .cloned()
            .collect()
    }

    fn set_rule(raw: &str, rule: Option<ModellingRule>) -> Edit {
        Edit::SetModellingRule {
            node_id: id(raw),
            rule,
        }
    }

    fn reference_type(editor: &NodeSetEditor, raw: &str) -> UAReferenceType {
        match editor.set().find_node(&id(raw)) {
            Some(UANode::ReferenceType(n)) => n.clone(),
            other => panic!("{raw} is not a ReferenceType: {other:?}"),
        }
    }

    fn is_abstract(editor: &NodeSetEditor, raw: &str) -> bool {
        match editor.set().find_node(&id(raw)).unwrap() {
            UANode::ObjectType(n) => n.is_abstract,
            UANode::VariableType(n) => n.is_abstract,
            UANode::DataType(n) => n.is_abstract,
            UANode::ReferenceType(n) => n.is_abstract,
            other => panic!("{raw} is not a type: {other:?}"),
        }
    }

    fn update_type(raw: &str, is_abstract: bool, symmetric: bool, inverse: Option<&str>) -> Edit {
        Edit::UpdateTypeAttributes {
            node_id: id(raw),
            is_abstract,
            symmetric,
            inverse_name: inverse.map(LocalizedText::new),
        }
    }

    #[test]
    fn reads_the_modelling_rule_whatever_the_reference_notation() {
        let editor = editor();
        assert_eq!(rule_of(&editor, "ns=1;i=2"), Some(ModellingRule::Mandatory));
        assert_eq!(rule_of(&editor, "ns=1;i=3"), None);
    }

    #[test]
    fn replaces_the_modelling_rule_in_the_notation_already_used() {
        let mut editor = editor();
        editor
            .apply(set_rule("ns=1;i=2", Some(ModellingRule::Optional)))
            .unwrap();
        assert_eq!(
            rule_references(&editor, "ns=1;i=2"),
            vec![Reference {
                reference_type: "i=37".into(),
                is_forward: true,
                target: ns0(OPTIONAL_ID),
            }]
        );
        // ほかの参照は残る
        assert_eq!(
            editor
                .set()
                .find_node(&id("ns=1;i=2"))
                .unwrap()
                .base()
                .references
                .len(),
            2
        );
    }

    #[test]
    fn adds_a_modelling_rule_with_the_alias_or_the_node_id() {
        let mut editor = editor();
        editor
            .apply(set_rule(
                "ns=1;i=3",
                Some(ModellingRule::OptionalPlaceholder),
            ))
            .unwrap();
        assert_eq!(
            rule_references(&editor, "ns=1;i=3"),
            vec![Reference {
                reference_type: "i=37".into(),
                is_forward: true,
                target: ns0(OPTIONAL_PLACEHOLDER_ID),
            }]
        );
        assert_eq!(
            rule_of(&editor, "ns=1;i=3"),
            Some(ModellingRule::OptionalPlaceholder)
        );

        let mut set = crate::xml::read_nodeset(XML).unwrap();
        set.aliases.push(crate::domain::Alias {
            alias: "HasModellingRule".into(),
            node_id: ns0(HAS_MODELLING_RULE_ID),
        });
        let mut editor = NodeSetEditor::new(set);
        editor
            .apply(set_rule(
                "ns=1;i=3",
                Some(ModellingRule::MandatoryPlaceholder),
            ))
            .unwrap();
        assert_eq!(
            rule_references(&editor, "ns=1;i=3")[0].reference_type,
            "HasModellingRule"
        );
        assert_eq!(
            rule_of(&editor, "ns=1;i=3"),
            Some(ModellingRule::MandatoryPlaceholder)
        );
    }

    #[test]
    fn removes_the_modelling_rule_and_can_undo_it() {
        let mut editor = editor();
        let focus = editor.apply(set_rule("ns=1;i=2", None)).unwrap();
        assert_eq!(focus, Some(id("ns=1;i=2")));
        assert!(rule_references(&editor, "ns=1;i=2").is_empty());
        editor.undo().unwrap();
        assert_eq!(rule_of(&editor, "ns=1;i=2"), Some(ModellingRule::Mandatory));
    }

    #[test]
    fn only_instances_have_a_modelling_rule() {
        let mut editor = editor();
        assert_eq!(
            editor.apply(set_rule("ns=1;i=1", Some(ModellingRule::Mandatory))),
            Err(EditError::NoModellingRule(id("ns=1;i=1")))
        );
        assert_eq!(
            editor.apply(set_rule("ns=1;i=99", None)),
            Err(EditError::NodeNotFound(id("ns=1;i=99")))
        );
        assert!(!editor.can_undo());
    }

    #[test]
    fn modelling_rules_are_named_as_in_the_standard() {
        let rule: ModellingRule = serde_json::from_str("\"MandatoryPlaceholder\"").unwrap();
        assert_eq!(rule, ModellingRule::MandatoryPlaceholder);
        assert_eq!(
            serde_json::to_string(&ModellingRule::Optional).unwrap(),
            "\"Optional\""
        );
    }

    #[test]
    fn updates_is_abstract_of_object_variable_and_data_types() {
        let mut editor = editor();
        for raw in ["ns=1;i=1", "ns=1;i=5", "ns=1;i=6"] {
            let focus = editor.apply(update_type(raw, true, false, None)).unwrap();
            assert_eq!(focus, Some(id(raw)));
            assert!(is_abstract(&editor, raw), "{raw}");
        }
        editor.undo().unwrap();
        assert!(!is_abstract(&editor, "ns=1;i=6"));
    }

    #[test]
    fn updates_the_attributes_of_a_reference_type() {
        let mut editor = editor();
        editor
            .apply(update_type("ns=1;i=4", true, false, Some("SuppliedBy")))
            .unwrap();
        let feeds = reference_type(&editor, "ns=1;i=4");
        assert!(feeds.is_abstract);
        assert_eq!(feeds.inverse_name, Some(LocalizedText::new("SuppliedBy")));
        // 翻訳は残す
        assert_eq!(feeds.additional_inverse_names.len(), 1);

        // 対称な参照型には InverseName が無い。外すと翻訳も消える
        editor
            .apply(update_type("ns=1;i=4", false, true, Some("  ")))
            .unwrap();
        let feeds = reference_type(&editor, "ns=1;i=4");
        assert!(feeds.symmetric);
        assert_eq!(feeds.inverse_name, None);
        assert!(feeds.additional_inverse_names.is_empty());
    }

    #[test]
    fn a_symmetric_reference_type_has_no_inverse_name() {
        let mut editor = editor();
        assert_eq!(
            editor.apply(update_type("ns=1;i=4", false, true, Some("FedBy"))),
            Err(EditError::SymmetricWithInverseName(id("ns=1;i=4")))
        );
        assert!(!editor.can_undo());
    }

    #[test]
    fn only_types_have_type_attributes() {
        let mut editor = editor();
        assert_eq!(
            editor.apply(update_type("ns=1;i=3", true, false, None)),
            Err(EditError::NotATypeNode(id("ns=1;i=3")))
        );
        assert_eq!(
            editor.apply(update_type("ns=1;i=99", true, false, None)),
            Err(EditError::NodeNotFound(id("ns=1;i=99")))
        );
    }

    #[test]
    fn type_attribute_edits_are_read_from_json() {
        let edit: Edit = serde_json::from_str(
            r#"{"type":"updateTypeAttributes","nodeId":"ns=1;i=1","isAbstract":true}"#,
        )
        .unwrap();
        assert_eq!(edit, update_type("ns=1;i=1", true, false, None));
        let edit: Edit = serde_json::from_str(
            r#"{"type":"setModellingRule","nodeId":"ns=1;i=2","rule":"Optional"}"#,
        )
        .unwrap();
        assert_eq!(edit, set_rule("ns=1;i=2", Some(ModellingRule::Optional)));
    }
}
