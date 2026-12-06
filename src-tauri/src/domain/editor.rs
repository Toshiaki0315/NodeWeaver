//! NodeSet の編集操作（ノードの追加・更新・削除）と Undo / Redo

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{
    defaults, Identifier, LocalizedText, NodeBase, NodeClass, NodeId, NodeSet, NodeSetOverview,
    QualifiedName, Reference, UADataType, UAMethod, UANode, UAObject, UAObjectType,
    UAReferenceType, UAVariable, UAVariableType,
};

/// HasTypeDefinition / HasProperty と、新規インスタンスの既定 TypeDefinition（すべて ns=0）
const HAS_TYPE_DEFINITION: &str = "HasTypeDefinition";
const HAS_PROPERTY_ID: u32 = 46;
const BASE_OBJECT_TYPE_ID: u32 = 58;
const BASE_DATA_VARIABLE_TYPE_ID: u32 = 63;
const PROPERTY_TYPE_ID: u32 = 68;

/// 保持する Undo 履歴の最大数（超えた分は古いものから捨てる）
pub const HISTORY_LIMIT: usize = 100;

/// 新規ノードを親に結び付ける階層参照
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParentLink {
    pub node_id: NodeId,
    /// 親 → 子の階層参照型（例: `HasComponent`）。子側に逆方向参照として記録する
    pub reference_type: String,
}

/// Frontend から送られる編集コマンド
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Edit {
    /// ノードを追加する。`node_id` 省略時は BrowseName の名前空間で空いている数値 ID を割り当てる
    AddNode {
        node_class: NodeClass,
        browse_name: QualifiedName,
        #[serde(default)]
        node_id: Option<NodeId>,
        #[serde(default)]
        parent: Option<ParentLink>,
    },
    /// 共通属性（BrowseName / DisplayName / Description）を置き換える
    UpdateNode {
        node_id: NodeId,
        browse_name: QualifiedName,
        display_name: LocalizedText,
        #[serde(default)]
        description: Option<LocalizedText>,
    },
    /// ノードを削除し、そのノードを指す参照・ParentNodeId も取り除く
    DeleteNode { node_id: NodeId },
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EditError {
    #[error("NodeId {0} already exists")]
    DuplicateNodeId(NodeId),
    #[error("Node {0} was not found")]
    NodeNotFound(NodeId),
    #[error("Parent node {0} was not found")]
    ParentNotFound(NodeId),
    #[error("Nothing to undo")]
    NothingToUndo,
    #[error("Nothing to redo")]
    NothingToRedo,
}

/// 編集中の NodeSet と操作履歴
#[derive(Debug, Clone)]
pub struct NodeSetEditor {
    set: NodeSet,
    undo_stack: VecDeque<NodeSet>,
    redo_stack: Vec<NodeSet>,
    /// 最後に保存（または読み込み）した時点の内容
    saved: NodeSet,
    /// 読み込み時に取り込めず、保存すると失われる内容
    dropped_content: Vec<String>,
}

impl NodeSetEditor {
    pub fn new(set: NodeSet) -> Self {
        Self {
            saved: set.clone(),
            set,
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
            dropped_content: Vec::new(),
        }
    }

    /// 読み込み時に取り込めなかった内容を記録する
    pub fn with_dropped_content(self, dropped_content: Vec<String>) -> Self {
        Self {
            dropped_content,
            ..self
        }
    }

    pub fn dropped_content(&self) -> &[String] {
        &self.dropped_content
    }

    /// 最後の保存（読み込み）時点から内容が変わっているか
    pub fn is_dirty(&self) -> bool {
        self.set != self.saved
    }

    /// 現在の内容を保存済みとして記録する。保存した時点で取り込めなかった内容は失われたものとする
    pub fn mark_saved(&mut self) {
        self.saved = self.set.clone();
        self.dropped_content.clear();
    }

    pub fn set(&self) -> &NodeSet {
        &self.set
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// 編集を適用し、画面でフォーカスすべきノード（追加・更新したノード）を返す。
    /// 失敗時は NodeSet・履歴とも変更しない。
    pub fn apply(&mut self, edit: Edit) -> Result<Option<NodeId>, EditError> {
        let mut next = self.set.clone();
        let focus = apply_edit(&mut next, edit)?;
        self.undo_stack
            .push_back(std::mem::replace(&mut self.set, next));
        if self.undo_stack.len() > HISTORY_LIMIT {
            self.undo_stack.pop_front();
        }
        self.redo_stack.clear();
        Ok(focus)
    }

    pub fn undo(&mut self) -> Result<(), EditError> {
        let previous = self.undo_stack.pop_back().ok_or(EditError::NothingToUndo)?;
        self.redo_stack
            .push(std::mem::replace(&mut self.set, previous));
        Ok(())
    }

    pub fn redo(&mut self) -> Result<(), EditError> {
        let next = self.redo_stack.pop().ok_or(EditError::NothingToRedo)?;
        self.undo_stack
            .push_back(std::mem::replace(&mut self.set, next));
        Ok(())
    }
}

fn ns0(id: u32) -> NodeId {
    NodeId::numeric(0, id)
}

fn apply_edit(set: &mut NodeSet, edit: Edit) -> Result<Option<NodeId>, EditError> {
    match edit {
        Edit::AddNode {
            node_class,
            browse_name,
            node_id,
            parent,
        } => add_node(set, node_class, browse_name, node_id, parent).map(Some),
        Edit::UpdateNode {
            node_id,
            browse_name,
            display_name,
            description,
        } => {
            let node = set
                .nodes
                .iter_mut()
                .find(|n| n.node_id() == &node_id)
                .ok_or_else(|| EditError::NodeNotFound(node_id.clone()))?;
            let base = node.base_mut();
            base.browse_name = browse_name;
            base.display_name = display_name;
            base.description = description;
            Ok(Some(node_id))
        }
        Edit::DeleteNode { node_id } => {
            delete_node(set, &node_id)?;
            Ok(None)
        }
    }
}

/// 名前空間内で最大の数値 Identifier + 1（未使用なら 1）
fn next_numeric_node_id(set: &NodeSet, namespace_index: u16) -> NodeId {
    let max = set
        .nodes
        .iter()
        .filter_map(|n| match n.node_id() {
            NodeId {
                namespace_index: ns,
                identifier: Identifier::Numeric(value),
            } if *ns == namespace_index => Some(*value),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    NodeId::numeric(namespace_index, max + 1)
}

fn add_node(
    set: &mut NodeSet,
    node_class: NodeClass,
    browse_name: QualifiedName,
    node_id: Option<NodeId>,
    parent: Option<ParentLink>,
) -> Result<NodeId, EditError> {
    let node_id = node_id.unwrap_or_else(|| next_numeric_node_id(set, browse_name.namespace_index));
    if set.find_node(&node_id).is_some() {
        return Err(EditError::DuplicateNodeId(node_id));
    }
    if let Some(link) = &parent {
        if set.find_node(&link.node_id).is_none() {
            return Err(EditError::ParentNotFound(link.node_id.clone()));
        }
    }

    let mut base = NodeBase::new(node_id.clone(), browse_name);
    let is_property = parent.as_ref().is_some_and(|link| {
        set.resolve_node_id(&link.reference_type) == Ok(ns0(HAS_PROPERTY_ID))
            || link.reference_type.trim() == "HasProperty"
    });
    let parent_node_id = parent.as_ref().map(|link| link.node_id.clone());
    if let Some(link) = parent {
        base.references.push(Reference {
            reference_type: link.reference_type,
            is_forward: false,
            target: link.node_id,
        });
    }
    let type_definition = match node_class {
        NodeClass::Object => Some(BASE_OBJECT_TYPE_ID),
        NodeClass::Variable if is_property => Some(PROPERTY_TYPE_ID),
        NodeClass::Variable => Some(BASE_DATA_VARIABLE_TYPE_ID),
        _ => None,
    };
    if let Some(id) = type_definition {
        base.references.push(Reference {
            reference_type: HAS_TYPE_DEFINITION.into(),
            is_forward: true,
            target: ns0(id),
        });
    }

    set.nodes.push(new_node(node_class, base, parent_node_id));
    Ok(node_id)
}

/// ノードクラスごとの仕様既定値でノードを生成する
fn new_node(class: NodeClass, base: NodeBase, parent_node_id: Option<NodeId>) -> UANode {
    match class {
        NodeClass::Object => UANode::Object(UAObject {
            base,
            parent_node_id,
            event_notifier: defaults::EVENT_NOTIFIER,
        }),
        NodeClass::Variable => UANode::Variable(UAVariable {
            base,
            parent_node_id,
            data_type: defaults::DATA_TYPE.into(),
            value_rank: defaults::VALUE_RANK,
            array_dimensions: None,
            access_level: defaults::ACCESS_LEVEL,
            user_access_level: defaults::ACCESS_LEVEL,
            historizing: false,
            value: None,
        }),
        NodeClass::Method => UANode::Method(UAMethod {
            base,
            parent_node_id,
            executable: defaults::EXECUTABLE,
            method_declaration_id: None,
        }),
        NodeClass::ObjectType => UANode::ObjectType(UAObjectType {
            base,
            is_abstract: defaults::IS_ABSTRACT,
        }),
        NodeClass::VariableType => UANode::VariableType(UAVariableType {
            base,
            data_type: defaults::DATA_TYPE.into(),
            value_rank: defaults::VALUE_RANK,
            array_dimensions: None,
            is_abstract: defaults::IS_ABSTRACT,
            value: None,
        }),
        NodeClass::DataType => UANode::DataType(UADataType {
            base,
            is_abstract: defaults::IS_ABSTRACT,
            definition: None,
        }),
        NodeClass::ReferenceType => UANode::ReferenceType(UAReferenceType {
            base,
            is_abstract: defaults::IS_ABSTRACT,
            symmetric: defaults::SYMMETRIC,
            inverse_name: None,
            additional_inverse_names: Vec::new(),
        }),
    }
}

fn parent_node_id_mut(node: &mut UANode) -> Option<&mut Option<NodeId>> {
    match node {
        UANode::Object(n) => Some(&mut n.parent_node_id),
        UANode::Variable(n) => Some(&mut n.parent_node_id),
        UANode::Method(n) => Some(&mut n.parent_node_id),
        _ => None,
    }
}

/// 最初に見つかったノードを削除する。同じ NodeId のノードが残らない場合のみ、それを指す参照も取り除く
fn delete_node(set: &mut NodeSet, node_id: &NodeId) -> Result<(), EditError> {
    let index = set
        .nodes
        .iter()
        .position(|n| n.node_id() == node_id)
        .ok_or_else(|| EditError::NodeNotFound(node_id.clone()))?;
    set.nodes.remove(index);
    if set.find_node(node_id).is_some() {
        return Ok(());
    }
    for node in &mut set.nodes {
        node.base_mut().references.retain(|r| &r.target != node_id);
        if let Some(parent) = parent_node_id_mut(node) {
            if parent.as_ref() == Some(node_id) {
                *parent = None;
            }
        }
    }
    Ok(())
}

/// エディタの現在状態（IPC で Frontend に渡すペイロード）
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorView {
    pub overview: NodeSetOverview,
    pub can_undo: bool,
    pub can_redo: bool,
    /// 未保存の変更があるか
    pub dirty: bool,
    /// 保存すると失われる、読み込み時に取り込めなかった内容
    pub dropped_content: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus_node_id: Option<NodeId>,
}

impl EditorView {
    pub fn new(editor: &NodeSetEditor, focus_node_id: Option<NodeId>) -> Self {
        Self {
            overview: NodeSetOverview::new(editor.set().clone()),
            can_undo: editor.can_undo(),
            can_redo: editor.can_redo(),
            dirty: editor.is_dirty(),
            dropped_content: editor.dropped_content().to_vec(),
            focus_node_id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Reference, UANode};

    const MINIMAL: &str = include_str!("../../tests/fixtures/minimal_nodeset2.xml");

    fn editor() -> NodeSetEditor {
        NodeSetEditor::new(crate::xml::read_nodeset(MINIMAL).unwrap())
    }

    fn device() -> NodeId {
        NodeId::numeric(1, 1001)
    }

    fn temperature() -> NodeId {
        NodeId::numeric(1, 1002)
    }

    fn add(class: NodeClass, name: &str, parent: Option<(&NodeId, &str)>) -> Edit {
        Edit::AddNode {
            node_class: class,
            browse_name: QualifiedName::parse(name).unwrap(),
            node_id: None,
            parent: parent.map(|(node_id, reference_type)| ParentLink {
                node_id: node_id.clone(),
                reference_type: reference_type.into(),
            }),
        }
    }

    fn reference(reference_type: &str, is_forward: bool, target: NodeId) -> Reference {
        Reference {
            reference_type: reference_type.into(),
            is_forward,
            target,
        }
    }

    fn find<'a>(editor: &'a NodeSetEditor, node_id: &NodeId) -> &'a UANode {
        editor.set().find_node(node_id).unwrap()
    }

    #[test]
    fn new_editor_has_no_history() {
        let editor = editor();
        assert_eq!(editor.set().nodes.len(), 2);
        assert!(!editor.can_undo());
        assert!(!editor.can_redo());
    }

    #[test]
    fn adds_variable_under_parent_with_next_free_node_id() {
        let mut editor = editor();
        let focus = editor
            .apply(add(
                NodeClass::Variable,
                "1:Pressure",
                Some((&device(), "HasComponent")),
            ))
            .unwrap();
        let new_id = NodeId::numeric(1, 1003);
        assert_eq!(focus, Some(new_id.clone()));

        let UANode::Variable(var) = find(&editor, &new_id) else {
            panic!("expected a variable")
        };
        assert_eq!(var.base.browse_name, QualifiedName::new(1, "Pressure"));
        assert_eq!(var.base.display_name, LocalizedText::new("Pressure"));
        assert_eq!(var.parent_node_id, Some(device()));
        assert_eq!(var.data_type, "i=24");
        assert_eq!(var.value_rank, -1);
        assert_eq!(var.access_level, 1);
        assert_eq!(
            var.base.references,
            vec![
                reference("HasComponent", false, device()),
                reference("HasTypeDefinition", true, NodeId::numeric(0, 63)),
            ]
        );
        assert!(editor.can_undo());
    }

    #[test]
    fn new_nodes_get_class_specific_defaults_and_type_definitions() {
        let mut editor = editor();
        let cases = [
            (NodeClass::Object, "1:Motor", Some(NodeId::numeric(0, 58))),
            (NodeClass::Method, "1:Start", None),
            (NodeClass::ObjectType, "1:MotorType", None),
            (NodeClass::VariableType, "1:SpeedType", None),
            (NodeClass::DataType, "1:Mode", None),
            (NodeClass::ReferenceType, "1:Drives", None),
        ];
        for (class, name, type_definition) in cases {
            let id = editor.apply(add(class, name, None)).unwrap().unwrap();
            let node = find(&editor, &id);
            assert_eq!(node.node_class(), class);
            let expected: Vec<_> = type_definition
                .into_iter()
                .map(|target| reference("HasTypeDefinition", true, target))
                .collect();
            assert_eq!(node.base().references, expected, "{class:?}");
        }
        let ids: Vec<_> = editor.set().nodes[2..]
            .iter()
            .map(|n| n.node_id().to_string())
            .collect();
        assert_eq!(
            ids,
            [
                "ns=1;i=1003",
                "ns=1;i=1004",
                "ns=1;i=1005",
                "ns=1;i=1006",
                "ns=1;i=1007",
                "ns=1;i=1008"
            ]
        );
        assert!(matches!(
            find(&editor, &NodeId::numeric(1, 1004)),
            UANode::Method(m) if m.executable && m.parent_node_id.is_none()
        ));
    }

    #[test]
    fn property_variables_use_property_type() {
        let mut editor = editor();
        let id = editor
            .apply(add(
                NodeClass::Variable,
                "1:Unit",
                Some((&temperature(), "HasProperty")),
            ))
            .unwrap()
            .unwrap();
        assert_eq!(
            find(&editor, &id).base().references[1],
            reference("HasTypeDefinition", true, NodeId::numeric(0, 68))
        );
    }

    #[test]
    fn allocates_ids_in_the_browse_name_namespace() {
        let mut editor = editor();
        let id = editor
            .apply(add(NodeClass::Object, "2:Other", None))
            .unwrap();
        assert_eq!(id, Some(NodeId::numeric(2, 1)));
    }

    #[test]
    fn adds_node_with_explicit_node_id() {
        let mut editor = editor();
        let edit = Edit::AddNode {
            node_class: NodeClass::Object,
            browse_name: QualifiedName::new(1, "Named"),
            node_id: Some(NodeId::string(1, "Named")),
            parent: None,
        };
        assert_eq!(
            editor.apply(edit).unwrap(),
            Some(NodeId::string(1, "Named"))
        );
    }

    #[test]
    fn rejects_invalid_additions_without_changing_state() {
        let mut editor = editor();
        let duplicate = Edit::AddNode {
            node_class: NodeClass::Object,
            browse_name: QualifiedName::new(1, "Dup"),
            node_id: Some(device()),
            parent: None,
        };
        assert_eq!(
            editor.apply(duplicate),
            Err(EditError::DuplicateNodeId(device()))
        );
        let missing_parent = NodeId::numeric(1, 9);
        assert_eq!(
            editor.apply(add(
                NodeClass::Object,
                "1:X",
                Some((&missing_parent, "Organizes"))
            )),
            Err(EditError::ParentNotFound(missing_parent))
        );
        assert_eq!(editor.set().nodes.len(), 2);
        assert!(!editor.can_undo());
    }

    #[test]
    fn updates_common_attributes() {
        let mut editor = editor();
        let focus = editor
            .apply(Edit::UpdateNode {
                node_id: temperature(),
                browse_name: QualifiedName::new(1, "Temp"),
                display_name: LocalizedText {
                    locale: Some("ja".into()),
                    text: "温度".into(),
                },
                description: Some(LocalizedText::new("Measured value")),
            })
            .unwrap();
        assert_eq!(focus, Some(temperature()));
        let base = find(&editor, &temperature()).base();
        assert_eq!(base.browse_name, QualifiedName::new(1, "Temp"));
        assert_eq!(base.display_name.text, "温度");
        assert_eq!(base.description, Some(LocalizedText::new("Measured value")));
        // 参照は維持される
        assert_eq!(base.references.len(), 2);

        let missing = NodeId::numeric(1, 5);
        assert_eq!(
            editor.apply(Edit::UpdateNode {
                node_id: missing.clone(),
                browse_name: QualifiedName::new(1, "X"),
                display_name: LocalizedText::new("X"),
                description: None,
            }),
            Err(EditError::NodeNotFound(missing))
        );
    }

    #[test]
    fn deletes_node_and_references_pointing_to_it() {
        let mut editor = editor();
        let child = editor
            .apply(add(
                NodeClass::Variable,
                "1:Child",
                Some((&device(), "HasComponent")),
            ))
            .unwrap()
            .unwrap();
        let method = editor
            .apply(add(
                NodeClass::Method,
                "1:Reset",
                Some((&device(), "HasComponent")),
            ))
            .unwrap()
            .unwrap();
        let object_type = editor
            .apply(add(NodeClass::ObjectType, "1:DeviceType", None))
            .unwrap()
            .unwrap();

        assert_eq!(
            editor.apply(Edit::DeleteNode { node_id: device() }),
            Ok(None)
        );
        assert!(editor.set().find_node(&device()).is_none());
        assert!(matches!(
            find(&editor, &method),
            UANode::Method(m) if m.parent_node_id.is_none()
        ));
        assert!(editor.set().find_node(&object_type).is_some());
        for id in [temperature(), child] {
            let node = find(&editor, &id);
            assert!(
                node.base().references.iter().all(|r| r.target != device()),
                "{id} still references the deleted node"
            );
            if let UANode::Variable(var) = node {
                assert_eq!(var.parent_node_id, None);
            }
        }

        assert_eq!(
            editor.apply(Edit::DeleteNode { node_id: device() }),
            Err(EditError::NodeNotFound(device()))
        );
    }

    #[test]
    fn deleting_one_of_duplicate_nodes_keeps_references_to_the_other() {
        let mut set = crate::xml::read_nodeset(MINIMAL).unwrap();
        set.nodes.push(set.nodes[0].clone());
        let mut editor = NodeSetEditor::new(set);
        editor
            .apply(Edit::DeleteNode { node_id: device() })
            .unwrap();
        assert!(editor.set().find_node(&device()).is_some());
        assert_eq!(
            find(&editor, &temperature()).base().references[0].target,
            device()
        );
    }

    #[test]
    fn undo_and_redo_restore_snapshots() {
        let mut editor = editor();
        let original = editor.set().clone();
        assert_eq!(editor.undo(), Err(EditError::NothingToUndo));
        assert_eq!(editor.redo(), Err(EditError::NothingToRedo));

        editor
            .apply(Edit::DeleteNode {
                node_id: temperature(),
            })
            .unwrap();
        let after_delete = editor.set().clone();

        editor.undo().unwrap();
        assert_eq!(editor.set(), &original);
        assert!(!editor.can_undo());
        assert!(editor.can_redo());

        editor.redo().unwrap();
        assert_eq!(editor.set(), &after_delete);
        assert!(editor.can_undo());
        assert!(!editor.can_redo());
    }

    #[test]
    fn new_edit_clears_redo_history() {
        let mut editor = editor();
        editor.apply(add(NodeClass::Object, "1:A", None)).unwrap();
        editor.undo().unwrap();
        assert!(editor.can_redo());
        editor.apply(add(NodeClass::Object, "1:B", None)).unwrap();
        assert!(!editor.can_redo());
    }

    #[test]
    fn history_is_limited() {
        let mut editor = editor();
        for i in 0..(HISTORY_LIMIT + 5) {
            editor
                .apply(add(NodeClass::Object, &format!("1:N{i}"), None))
                .unwrap();
        }
        let mut undone = 0;
        while editor.undo().is_ok() {
            undone += 1;
        }
        assert_eq!(undone, HISTORY_LIMIT);
        // 最古の 5 件の追加は取り消せない
        assert_eq!(editor.set().nodes.len(), 2 + 5);
    }

    #[test]
    fn deserializes_edit_commands_from_frontend_json() {
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "addNode",
            "nodeClass": "Variable",
            "browseName": "1:Speed",
            "parent": {"nodeId": "ns=1;i=1001", "referenceType": "HasComponent"}
        }))
        .unwrap();
        assert_eq!(
            edit,
            add(
                NodeClass::Variable,
                "1:Speed",
                Some((&device(), "HasComponent"))
            )
        );

        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "updateNode",
            "nodeId": "ns=1;i=1002",
            "browseName": "1:T",
            "displayName": {"text": "T"}
        }))
        .unwrap();
        assert!(matches!(
            edit,
            Edit::UpdateNode {
                description: None,
                ..
            }
        ));

        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "deleteNode", "nodeId": "i=1"
        }))
        .unwrap();
        assert_eq!(
            edit,
            Edit::DeleteNode {
                node_id: NodeId::numeric(0, 1)
            }
        );
    }

    #[test]
    fn editor_view_reports_overview_and_history_flags() {
        let mut editor = editor();
        editor.apply(add(NodeClass::Object, "1:A", None)).unwrap();
        let view = EditorView::new(&editor, Some(device()));
        assert_eq!(view.overview, NodeSetOverview::new(editor.set().clone()));
        assert!(view.can_undo);
        assert!(!view.can_redo);

        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["canUndo"], true);
        assert_eq!(json["focusNodeId"], "ns=1;i=1001");
        assert!(serde_json::to_value(EditorView::new(&editor, None))
            .unwrap()
            .get("focusNodeId")
            .is_none());
    }

    #[test]
    fn edit_errors_have_messages() {
        assert_eq!(
            EditError::DuplicateNodeId(device()).to_string(),
            "NodeId ns=1;i=1001 already exists"
        );
        assert_eq!(
            EditError::NodeNotFound(device()).to_string(),
            "Node ns=1;i=1001 was not found"
        );
        assert_eq!(
            EditError::ParentNotFound(device()).to_string(),
            "Parent node ns=1;i=1001 was not found"
        );
        assert_eq!(EditError::NothingToUndo.to_string(), "Nothing to undo");
        assert_eq!(EditError::NothingToRedo.to_string(), "Nothing to redo");
    }

    #[test]
    fn tracks_unsaved_changes_against_the_last_save() {
        let mut editor = editor();
        assert!(!editor.is_dirty());

        editor.apply(add(NodeClass::Object, "1:A", None)).unwrap();
        assert!(editor.is_dirty());
        editor.undo().unwrap();
        assert!(
            !editor.is_dirty(),
            "undoing back to the saved state is clean"
        );

        editor.redo().unwrap();
        editor.mark_saved();
        assert!(!editor.is_dirty());
        editor.undo().unwrap();
        assert!(
            editor.is_dirty(),
            "the saved state now includes the addition"
        );
    }

    #[test]
    fn saving_clears_the_dropped_content_report() {
        let mut editor = editor().with_dropped_content(vec!["Value".into()]);
        assert_eq!(editor.dropped_content(), ["Value".to_string()]);
        assert!(!editor.is_dirty());

        editor.mark_saved();
        assert!(editor.dropped_content().is_empty());
    }

    #[test]
    fn editor_view_reports_save_state() {
        let mut editor = editor().with_dropped_content(vec!["UAView".into()]);
        editor.apply(add(NodeClass::Object, "1:A", None)).unwrap();
        let view = EditorView::new(&editor, None);
        assert!(view.dirty);
        assert_eq!(view.dropped_content, ["UAView".to_string()]);

        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["dirty"], true);
        assert_eq!(json["droppedContent"], serde_json::json!(["UAView"]));
    }
}
