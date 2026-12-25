//! NodeSet の編集操作（ノードの追加・更新・削除）と Undo / Redo

use std::collections::{HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::access::{update_access, AccessAttributes};
use super::addin::default_instance_browse_name;
use super::analog::{update_analog, AnalogProperty, AnalogUpdate};
use super::csv_nodes::CsvError;
use super::definition::update_definition;
use super::design_notes::{set_design_notes, DesignNotes};
use super::events::{check_event_reference, subscribe_to_events};
use super::instantiate::instantiate;
use super::lookup::{existing_node_mut, node_position};
use super::members::{add_members, MemberChoice};
use super::metadata::{update_metadata, NodeMetadata};
use super::method_arguments::{update_method_arguments, ArgumentDirection};
use super::model_info::update_model_info;
use super::namespace_metadata::add_namespace_metadata;
use super::reference_type::same_reference_type;
use super::references::{ReferenceLibrary, ReferenceView};
use super::renumber::{change_node_ids, renumber_nodes};
use super::standard_ids::{
    ns0, HAS_PROPERTY, HAS_PROPERTY_ID, HAS_SUBTYPE, HAS_TYPE_DEFINITION, OBJECTS_FOLDER_ID,
    ORGANIZES, PROPERTY_TYPE_ID, STRUCTURE_ID,
};
use super::state_machine::{add_state, add_transition};
use super::subtree::{
    duplicate_node, duplicate_nodes, move_node, move_nodes, move_nodes_into, NodeIdAllocator,
};
use super::supertype::change_supertype;
use super::type_attributes::{
    set_modelling_rule, update_type_attributes, ModellingRule, TypeAttributes,
};
use super::value::type_layout;
use super::{
    defaults, Argument, DataTypeField, EuInformation, Identifier, LocalizedText, ModelTableEntry,
    NewNodeSetError, NodeBase, NodeClass, NodeId, NodeSet, NodeSetOverview, QualifiedName, Range,
    Reference, UADataType, UAMethod, UANode, UAObject, UAObjectType, UAReferenceType, UAVariable,
    UAVariableType,
};
use crate::xml::typed_value::{write_value, TypeLayout, Value};
use crate::xml::variant::{scalar_value_xml, VariantError};

/// NonHierarchicalReferences と、新規インスタンスの既定 TypeDefinition（すべて ns=0）
const NON_HIERARCHICAL_REFERENCES_ID: u32 = 32;
const BASE_OBJECT_TYPE_ID: u32 = 58;
const BASE_DATA_VARIABLE_TYPE_ID: u32 = 63;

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

/// Variable / VariableType の Value の変更方法
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ValueEdit {
    /// 今の Value をそのまま残す
    #[default]
    Keep,
    /// Value を取り除く
    Clear,
    /// DataType の組み込みスカラー型の値として、文字列から設定する
    Scalar { text: String },
    /// DataType の定義に沿った値（列挙型・Structure・配列・多次元配列）として設定する
    Typed { value: Value },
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
    /// 最上位にノードを追加する。インスタンスは Objects フォルダの下に置く。
    /// 型は `supertype` のサブタイプにし、省略時は標準の基底型のサブタイプにする
    AddTopLevelNode {
        node_class: NodeClass,
        browse_name: QualifiedName,
        #[serde(default)]
        supertype: Option<NodeId>,
    },
    /// Object・Variable に、型のインスタンス宣言（Optional・Placeholder など）から選んだ子を加える
    AddTypeMembers {
        node_id: NodeId,
        members: Vec<MemberChoice>,
    },
    /// Object の EventNotifier（イベントを購読できるか・履歴を読み書きできるかのビット）を置き換える
    SetEventNotifier { node_id: NodeId, event_notifier: u8 },
    /// Method を実行できるか（Executable）を置き換える
    SetExecutable { node_id: NodeId, executable: bool },
    /// SymbolicName・ReleaseStatus・Category・Documentation と、2 つ目以降のロケールの
    /// DisplayName・Description を置き換える
    UpdateNodeMetadata {
        node_id: NodeId,
        #[serde(flatten)]
        metadata: NodeMetadata,
    },
    /// WriteMask・UserWriteMask・AccessRestrictions・RolePermissions と、Variable の
    /// MinimumSamplingInterval を置き換える
    UpdateAccess {
        node_id: NodeId,
        #[serde(flatten)]
        access: AccessAttributes,
    },
    /// 設計書だけに書く項目（担当・更新周期など）を置き換える
    SetDesignNotes {
        node_id: NodeId,
        #[serde(flatten)]
        notes: DesignNotes,
    },
    /// ステートマシンの型に State を足す（`number` を省くと次の番号。`initial` なら最初の状態）
    AddState {
        node_id: NodeId,
        browse_name: QualifiedName,
        #[serde(default)]
        number: Option<u32>,
        #[serde(default)]
        initial: bool,
    },
    /// ステートマシンの型に、State `from` から `to` への Transition を足す
    AddTransition {
        node_id: NodeId,
        browse_name: QualifiedName,
        #[serde(default)]
        number: Option<u32>,
        from: NodeId,
        to: NodeId,
    },
    /// この NodeSet の名前空間の NamespaceMetadata（NamespaceMetadataType のインスタンス）を、
    /// モデル情報から作る（すでにあれば版と発行日を合わせる）
    AddNamespaceMetadata,
    /// 型の上位の型（HasSubtype）を変える。上位の型は参照用 NodeSet や標準の型でもよい
    ChangeSupertype { node_id: NodeId, supertype: NodeId },
    /// 共通属性（BrowseName / DisplayName / Description）を置き換える
    UpdateNode {
        node_id: NodeId,
        browse_name: QualifiedName,
        display_name: LocalizedText,
        #[serde(default)]
        description: Option<LocalizedText>,
    },
    /// Object・Variable・Method の ModellingRule を置き換える。`rule` 省略時は取り除く
    SetModellingRule {
        node_id: NodeId,
        #[serde(default)]
        rule: Option<ModellingRule>,
    },
    /// 型の IsAbstract を更新する。ReferenceType では Symmetric・InverseName も更新する
    UpdateTypeAttributes {
        node_id: NodeId,
        is_abstract: bool,
        #[serde(default)]
        symmetric: bool,
        #[serde(default)]
        inverse_name: Option<LocalizedText>,
    },
    /// アナログ値の EngineeringUnits・EURange・InstrumentRange プロパティを置き換える。
    /// 省略したものは、`keep` に無ければ削除する
    UpdateAnalogProperties {
        node_id: NodeId,
        #[serde(default)]
        engineering_units: Option<EuInformation>,
        #[serde(default)]
        eu_range: Option<Range>,
        #[serde(default)]
        instrument_range: Option<Range>,
        #[serde(default)]
        keep: Vec<AnalogProperty>,
    },
    /// Variable / VariableType の DataType などの属性と Value を更新する。
    /// アクセス属性（`access_level` など）は Variable にだけ適用し、省略時は変えない
    UpdateVariable {
        node_id: NodeId,
        data_type: String,
        value_rank: i32,
        #[serde(default)]
        array_dimensions: Option<String>,
        #[serde(default)]
        access_level: Option<u32>,
        #[serde(default)]
        user_access_level: Option<u32>,
        #[serde(default)]
        historizing: Option<bool>,
        #[serde(default)]
        value: ValueEdit,
    },
    /// 型（ObjectType / VariableType）からインスタンスを作り、Mandatory な子ノードも複製する。
    /// `parent` 省略時は Objects フォルダの下に置く
    Instantiate {
        type_id: NodeId,
        /// 省略時は型の DefaultInstanceBrowseName（AddIn の既定の名前）を使う
        #[serde(default)]
        browse_name: Option<QualifiedName>,
        #[serde(default)]
        parent: Option<ParentLink>,
    },
    /// Method の InputArguments / OutputArguments を置き換える。
    /// プロパティが無ければ作り、引数が無くなれば削除する
    UpdateMethodArguments {
        node_id: NodeId,
        direction: ArgumentDirection,
        arguments: Vec<Argument>,
    },
    /// DataType の定義の Field（列挙型・OptionSet では値）を置き換える。定義が無ければ作る
    UpdateDataTypeDefinition {
        node_id: NodeId,
        fields: Vec<DataTypeField>,
    },
    /// 名前空間 URI とモデル表を置き換える（名前空間は書き換え・末尾への追加・末尾からの削除のみ）
    UpdateModelInfo {
        namespace_uris: Vec<String>,
        models: Vec<ModelTableEntry>,
    },
    /// ノードを削除し、そのノードを指す参照・ParentNodeId も取り除く
    DeleteNode { node_id: NodeId },
    /// ノードを子孫ごと複製し、同じ親の下に置く
    DuplicateNode { node_id: NodeId },
    /// ノード（Object・Variable・Method）を子孫ごと別の親の下へ移す
    MoveNode { node_id: NodeId, parent: ParentLink },
    /// 複数のノードをまとめて削除する（取り消しは 1 回）
    DeleteNodes { node_ids: Vec<NodeId> },
    /// 複数のノードをそれぞれ子孫ごと複製する（選んだ子孫は祖先と一緒に複製する）
    DuplicateNodes { node_ids: Vec<NodeId> },
    /// 複数のノードをそれぞれ子孫ごと別の親の下へ移す（選んだ子孫は祖先と一緒に移す）
    MoveNodes {
        node_ids: Vec<NodeId>,
        parent: ParentLink,
    },
    /// 複数のノードをそれぞれ子孫ごと `parent` の下へ移す（ドラッグ＆ドロップ）。
    /// 参照型は今の親とのつながりを引き継ぎ、分からなければ親と子から選ぶ
    MoveNodesInto {
        node_ids: Vec<NodeId>,
        parent: NodeId,
    },
    /// ノードの NodeId を変え、そのノードを指す参照・ParentNodeId・DataType・Alias なども書き換える
    ChangeNodeId {
        node_id: NodeId,
        new_node_id: NodeId,
    },
    /// 複数のノードを子孫ごと、`first`（数値の NodeId）から順に番号を振り直す
    RenumberNodes {
        node_ids: Vec<NodeId>,
        first: NodeId,
    },
    /// `node_id` のノードに参照を記録する
    AddReference {
        node_id: NodeId,
        reference_type: String,
        is_forward: bool,
        target: NodeId,
    },
    /// 参照を削除する。両端のどちらに記録されていても（両方に記録されていても）取り除く
    DeleteReference {
        node_id: NodeId,
        reference_type: String,
        is_forward: bool,
        target: NodeId,
    },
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
    #[error("{0:?} nodes cannot be added at the top level")]
    NoTopLevelPlacement(NodeClass),
    #[error("Node {0} is not a Variable or VariableType")]
    NotAVariable(NodeId),
    #[error("Node {0} is not an ObjectType or VariableType")]
    NotAType(NodeId),
    #[error("Node {0} is not an ObjectType, VariableType, DataType or ReferenceType")]
    NotATypeNode(NodeId),
    #[error("Only Objects, Variables and Methods have a ModellingRule ({0})")]
    NoModellingRule(NodeId),
    #[error("{name}: Low ({low}) is greater than High ({high})")]
    LowAboveHigh {
        name: String,
        low: String,
        high: String,
    },
    #[error("Symmetric reference type {0} cannot have an InverseName")]
    SymmetricWithInverseName(NodeId),
    #[error("The type {0} has no DefaultInstanceBrowseName, so the instance needs a BrowseName")]
    NoDefaultBrowseName(NodeId),
    #[error("MinimumSamplingInterval {0} is not a number of milliseconds (0 or more, or -1)")]
    InvalidSamplingInterval(String),
    #[error("Role {0} is not a NodeId or an alias")]
    InvalidRole(String),
    #[error("There is more than one permission for the role {0}")]
    DuplicateRole(String),
    #[error("Node {0} is not an ObjectType, so it cannot be a generated event")]
    NotAnEventType(NodeId),
    #[error("Node {0} is not an ObjectType, so it cannot have States and Transitions")]
    NotAStateMachine(NodeId),
    #[error("Node {0} is not a State of this state machine")]
    NotAState(NodeId),
    #[error("The state machine already has the initial state {0}")]
    InitialStateExists(NodeId),
    #[error("The number {0} is already used")]
    NumberInUse(u32),
    #[error("There is already a child named {0}")]
    ChildNameInUse(String),
    #[error("The NodeSet has no namespace of its own")]
    NoOwnNamespace,
    #[error("A translation needs a locale")]
    TranslationNeedsLocale,
    #[error("There is more than one text for the locale {0}")]
    DuplicateLocale(String),
    #[error("Node {0} is not an Object")]
    NotAnObject(NodeId),
    #[error("Node {0} is not an Object or Variable")]
    NotAnInstance(NodeId),
    #[error("The type of {node_id} has no member {browse_name} to add")]
    MemberNotFound {
        node_id: NodeId,
        browse_name: String,
    },
    #[error("{node_id} already has a child named {browse_name}")]
    MemberAlreadyExists {
        node_id: NodeId,
        browse_name: String,
    },
    #[error("A child made from the placeholder {0} needs a BrowseName")]
    PlaceholderNeedsName(String),
    #[error("{0} cannot be a subtype of itself or of one of its subtypes")]
    SupertypeCycle(NodeId),
    #[error("{supertype} is not the same kind of type as {node_id}")]
    SupertypeClassMismatch { node_id: NodeId, supertype: NodeId },
    #[error("{0} is an abstract type and cannot be instantiated")]
    AbstractType(NodeId),
    #[error("Namespace {0} is not in the namespace table of the model")]
    NamespaceNotInModel(String),
    #[error("Node {0} is not a Method")]
    NotAMethod(NodeId),
    #[error("An argument has no name")]
    EmptyArgumentName,
    #[error("There is more than one argument named {0}")]
    DuplicateArgumentName(String),
    #[error("DataType {0} is not a NodeId, an alias or a built-in type")]
    InvalidDataType(String),
    #[error("Node {0} is not a DataType")]
    NotADataType(NodeId),
    #[error("DataType {0} is not a Structure, Union, Enumeration or OptionSet")]
    NoDefinition(NodeId),
    #[error("A field has no name")]
    EmptyFieldName,
    #[error("There is more than one field named {0}")]
    DuplicateFieldName(String),
    #[error("Field {0} has no value")]
    MissingFieldValue(String),
    #[error("More than one field has the value {0}")]
    DuplicateFieldValue(i32),
    #[error("EnumStrings can only hold the values 0, 1, 2, ... in order")]
    EnumStringsNeedSequentialValues,
    #[error("The DataType is empty")]
    EmptyDataType,
    #[error("ValueRank {0} is not valid")]
    InvalidValueRank(i32),
    #[error("ArrayDimensions {0} is not valid")]
    InvalidArrayDimensions(String),
    #[error("This kind of value cannot be edited (DataType {0})")]
    UnsupportedValue(String),
    #[error(transparent)]
    InvalidValue(VariantError),
    #[error("Target node {0} was not found")]
    TargetNotFound(NodeId),
    #[error("The reference type is empty")]
    EmptyReferenceType,
    #[error("No nodes are selected")]
    EmptySelection,
    #[error(transparent)]
    Csv(#[from] CsvError),
    #[error("No row of the CSV file can be added")]
    NoNodesToAdd,
    #[error("No node of the CSV file needs a new NodeId")]
    NoNodeIdsToAssign,
    #[error("Only Objects, Variables and Methods can be moved ({0})")]
    CannotMove(NodeId),
    #[error("{0} cannot be moved under itself or one of its children")]
    MoveIntoOwnSubtree(NodeId),
    #[error("Nodes cannot be pasted under {0}")]
    CannotPasteInto(NodeId),
    #[error("{node_id} already has a {reference_type} reference to {target}")]
    DuplicateReference {
        node_id: NodeId,
        reference_type: String,
        target: NodeId,
    },
    #[error("{node_id} has no {reference_type} reference to {target}")]
    ReferenceNotFound {
        node_id: NodeId,
        reference_type: String,
        target: NodeId,
    },
    #[error(transparent)]
    InvalidNamespaceUri(NewNodeSetError),
    #[error("There is more than one namespace {0}")]
    DuplicateNamespaceUri(String),
    #[error("Namespace {index} ({uri}) is still in use and cannot be removed")]
    NamespaceInUse { index: u16, uri: String },
    #[error("A model has no URI")]
    EmptyModelUri,
    #[error("Model {0} is not one of the namespaces of the NodeSet")]
    UnknownModelUri(String),
    #[error("There is more than one model {0}")]
    DuplicateModelUri(String),
    #[error("{0} is not a date and time such as 2026-07-30T00:00:00Z")]
    InvalidPublicationDate(String),
    #[error("NodeId {0} is not in a namespace of the model")]
    NodeIdOutsideModel(NodeId),
    #[error("Renumbering starts from a numeric NodeId such as ns=1;i=1000, not {0}")]
    NotNumericNodeId(NodeId),
    #[error("There are not enough free numbers after {0}")]
    NoFreeNumbers(NodeId),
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
        self.apply_with_references(edit, &ReferenceLibrary::default())
    }

    /// `apply` と同じ。型のインスタンス化では、NodeSet に無い型を `library`（参照用 NodeSet）から探す
    pub fn apply_with_references(
        &mut self,
        edit: Edit,
        library: &ReferenceLibrary,
    ) -> Result<Option<NodeId>, EditError> {
        self.change(|set| apply_edit(set, edit, library))
    }

    /// `source`（別の NodeSet）の `node_ids` のノードを子孫ごと取り込む
    /// （`library` の参照型も使って子孫をたどる）。
    /// 1 回の編集として元に戻せる。最初に取り込んだノードの NodeId を返す
    pub fn import_nodes(
        &mut self,
        source: &NodeSet,
        library: &ReferenceLibrary,
        node_ids: &[NodeId],
        parent: Option<ParentLink>,
    ) -> Result<Option<NodeId>, EditError> {
        self.change(|set| {
            super::import::import_nodes(set, source, library, node_ids, parent)
                .map(|roots| roots.into_iter().next())
        })
    }

    /// コピーしたノードを子孫ごと `parent` の下（無ければ最上位）に貼り付ける。
    /// 1 回の編集として元に戻せる。最初に貼り付けたノードの NodeId を返す
    pub fn paste_nodes(
        &mut self,
        copied: &super::CopiedNodes,
        library: &ReferenceLibrary,
        parent: Option<&NodeId>,
    ) -> Result<Option<NodeId>, EditError> {
        self.change(|set| {
            super::clipboard::paste_nodes(set, copied, library, parent)
                .map(|roots| roots.into_iter().next())
        })
    }

    /// CSV（書き出しと同じ列）の問題の無い行のノードを作る。
    /// 1 回の編集として元に戻せる。最初に作ったノードの NodeId を返す
    pub fn add_csv_nodes(&mut self, csv: &str) -> Result<Option<NodeId>, EditError> {
        self.change(|set| {
            let added = super::csv_nodes::add_csv_nodes(set, csv)?;
            match added.first() {
                Some(first) => Ok(Some(first.clone())),
                None => Err(EditError::NoNodesToAdd),
            }
        })
    }

    /// UA-ModelCompiler 形式の NodeId 一覧 CSV に合わせて NodeId を変える。
    /// 1 回の編集として元に戻せる。変えたノードの数を返す
    pub fn assign_node_ids(&mut self, csv: &str) -> Result<usize, EditError> {
        self.change(|set| super::model_compiler::assign_node_ids(set, csv))
    }

    /// NodeSet の写しを `edit` で変え、成功すれば元の内容を履歴に積んで差し替える
    fn change<T>(
        &mut self,
        edit: impl FnOnce(&mut NodeSet) -> Result<T, EditError>,
    ) -> Result<T, EditError> {
        let mut next = self.set.clone();
        let result = edit(&mut next)?;
        self.undo_stack
            .push_back(std::mem::replace(&mut self.set, next));
        if self.undo_stack.len() > HISTORY_LIMIT {
            self.undo_stack.pop_front();
        }
        self.redo_stack.clear();
        Ok(result)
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

fn apply_edit(
    set: &mut NodeSet,
    edit: Edit,
    library: &ReferenceLibrary,
) -> Result<Option<NodeId>, EditError> {
    match edit {
        Edit::AddNode {
            node_class,
            browse_name,
            node_id,
            parent,
        } => add_node(set, node_class, browse_name, node_id, parent).map(Some),
        Edit::AddTopLevelNode {
            node_class,
            browse_name,
            supertype,
        } => {
            let node_id = add_top_level_node(set, node_class, browse_name)?;
            if let Some(supertype) = supertype {
                change_supertype(set, library, &node_id, supertype)?;
            }
            Ok(Some(node_id))
        }
        Edit::AddTypeMembers { node_id, members } => {
            add_members(set, library, &node_id, members)?;
            Ok(Some(node_id))
        }
        Edit::SetEventNotifier {
            node_id,
            event_notifier,
        } => {
            match existing_node_mut(set, &node_id)? {
                UANode::Object(object) => object.event_notifier = event_notifier,
                _ => return Err(EditError::NotAnObject(node_id)),
            }
            Ok(Some(node_id))
        }
        Edit::SetExecutable {
            node_id,
            executable,
        } => {
            match existing_node_mut(set, &node_id)? {
                UANode::Method(method) => method.executable = executable,
                _ => return Err(EditError::NotAMethod(node_id)),
            }
            Ok(Some(node_id))
        }
        Edit::UpdateNodeMetadata { node_id, metadata } => {
            update_metadata(set, &node_id, metadata)?;
            Ok(Some(node_id))
        }
        Edit::UpdateAccess { node_id, access } => {
            update_access(set, &node_id, access)?;
            Ok(Some(node_id))
        }
        Edit::SetDesignNotes { node_id, notes } => {
            set_design_notes(set, &node_id, notes)?;
            Ok(Some(node_id))
        }
        Edit::AddState {
            node_id,
            browse_name,
            number,
            initial,
        } => add_state(set, library, &node_id, browse_name, number, initial).map(Some),
        Edit::AddTransition {
            node_id,
            browse_name,
            number,
            from,
            to,
        } => add_transition(set, library, &node_id, browse_name, number, from, to).map(Some),
        Edit::AddNamespaceMetadata => add_namespace_metadata(set).map(Some),
        Edit::ChangeSupertype { node_id, supertype } => {
            change_supertype(set, library, &node_id, supertype)?;
            Ok(Some(node_id))
        }
        Edit::UpdateNode {
            node_id,
            browse_name,
            display_name,
            description,
        } => {
            let node = existing_node_mut(set, &node_id)?;
            let base = node.base_mut();
            base.browse_name = browse_name;
            base.display_name = display_name;
            base.description = description;
            Ok(Some(node_id))
        }
        Edit::UpdateAnalogProperties {
            node_id,
            engineering_units,
            eu_range,
            instrument_range,
            keep,
        } => {
            let update = AnalogUpdate {
                engineering_units,
                eu_range,
                instrument_range,
                keep,
            };
            update_analog(set, &node_id, update)?;
            Ok(Some(node_id))
        }
        Edit::SetModellingRule { node_id, rule } => {
            set_modelling_rule(set, &node_id, rule)?;
            Ok(Some(node_id))
        }
        Edit::UpdateTypeAttributes {
            node_id,
            is_abstract,
            symmetric,
            inverse_name,
        } => {
            let attributes = TypeAttributes {
                is_abstract,
                symmetric,
                inverse_name,
            };
            update_type_attributes(set, &node_id, attributes)?;
            Ok(Some(node_id))
        }
        Edit::UpdateVariable {
            node_id,
            data_type,
            value_rank,
            array_dimensions,
            access_level,
            user_access_level,
            historizing,
            value,
        } => {
            let update = VariableUpdate {
                data_type: data_type.trim().to_string(),
                value_rank,
                array_dimensions,
                access_level,
                user_access_level,
                historizing,
                value,
            };
            update_variable(set, library, &node_id, update)?;
            Ok(Some(node_id))
        }
        Edit::Instantiate {
            type_id,
            browse_name,
            parent,
        } => {
            let browse_name = browse_name
                .or_else(|| default_instance_browse_name(set, library, &type_id))
                .ok_or_else(|| EditError::NoDefaultBrowseName(type_id.clone()))?;
            instantiate(set, library, &type_id, browse_name, parent).map(Some)
        }
        Edit::UpdateMethodArguments {
            node_id,
            direction,
            arguments,
        } => {
            update_method_arguments(set, &node_id, direction, arguments)?;
            Ok(Some(node_id))
        }
        Edit::UpdateDataTypeDefinition { node_id, fields } => {
            update_definition(set, &node_id, fields)?;
            Ok(Some(node_id))
        }
        Edit::UpdateModelInfo {
            namespace_uris,
            models,
        } => {
            update_model_info(set, namespace_uris, models)?;
            Ok(None)
        }
        Edit::DeleteNode { node_id } => {
            delete_node(set, &node_id)?;
            Ok(None)
        }
        Edit::DuplicateNode { node_id } => duplicate_node(set, library, &node_id).map(Some),
        Edit::MoveNode { node_id, parent } => {
            move_node(set, library, &node_id, parent)?;
            Ok(Some(node_id))
        }
        Edit::DeleteNodes { node_ids } => {
            if node_ids.is_empty() {
                return Err(EditError::EmptySelection);
            }
            let mut deleted = HashSet::new();
            for node_id in &node_ids {
                if deleted.insert(node_id) {
                    delete_node(set, node_id)?;
                }
            }
            Ok(None)
        }
        Edit::DuplicateNodes { node_ids } => {
            Ok(duplicate_nodes(set, library, &node_ids)?.into_iter().next())
        }
        Edit::MoveNodes { node_ids, parent } => {
            move_nodes(set, library, &node_ids, parent)?;
            Ok(node_ids.into_iter().next())
        }
        Edit::MoveNodesInto { node_ids, parent } => {
            move_nodes_into(set, library, &node_ids, &parent)?;
            Ok(node_ids.into_iter().next())
        }
        Edit::ChangeNodeId {
            node_id,
            new_node_id,
        } => {
            let changes = HashMap::from([(node_id, new_node_id.clone())]);
            change_node_ids(set, &changes)?;
            Ok(Some(new_node_id))
        }
        Edit::RenumberNodes { node_ids, first } => {
            renumber_nodes(set, library, &node_ids, &first).map(Some)
        }
        Edit::AddReference {
            node_id,
            reference_type,
            is_forward,
            target,
        } => {
            let relation = Relation {
                source: node_id,
                reference_type: reference_type.trim().to_string(),
                is_forward,
                target,
            };
            add_reference(set, relation).map(Some)
        }
        Edit::DeleteReference {
            node_id,
            reference_type,
            is_forward,
            target,
        } => {
            let relation = Relation {
                source: node_id,
                reference_type,
                is_forward,
                target,
            };
            delete_reference(set, relation).map(Some)
        }
    }
}

/// Variable / VariableType に適用する属性
struct VariableUpdate {
    data_type: String,
    value_rank: i32,
    array_dimensions: Option<String>,
    access_level: Option<u32>,
    user_access_level: Option<u32>,
    historizing: Option<bool>,
    value: ValueEdit,
}

/// ValueRank の下限（-3: ScalarOrOneDimension）
pub(super) const MIN_VALUE_RANK: i32 = -3;

fn update_variable(
    set: &mut NodeSet,
    library: &ReferenceLibrary,
    node_id: &NodeId,
    update: VariableUpdate,
) -> Result<(), EditError> {
    let index = node_position(set, node_id)?;
    if !matches!(
        set.nodes[index],
        UANode::Variable(_) | UANode::VariableType(_)
    ) {
        return Err(EditError::NotAVariable(node_id.clone()));
    }
    if update.data_type.is_empty() {
        return Err(EditError::EmptyDataType);
    }
    if update.value_rank < MIN_VALUE_RANK {
        return Err(EditError::InvalidValueRank(update.value_rank));
    }
    let array_dimensions = normalize_array_dimensions(update.array_dimensions)?;
    let value = match update.value {
        ValueEdit::Keep => None,
        ValueEdit::Clear => Some(None),
        ValueEdit::Scalar { text } => Some(Some(scalar_value(
            set,
            library,
            &update.data_type,
            update.value_rank,
            &text,
        )?)),
        ValueEdit::Typed { value } => Some(Some(typed_value(
            set,
            library,
            &update.data_type,
            update.value_rank,
            &value,
        )?)),
    };

    match &mut set.nodes[index] {
        UANode::Variable(var) => {
            var.data_type = update.data_type;
            var.value_rank = update.value_rank;
            var.array_dimensions = array_dimensions;
            var.access_level = update.access_level.unwrap_or(var.access_level);
            var.user_access_level = update.user_access_level.unwrap_or(var.user_access_level);
            var.historizing = update.historizing.unwrap_or(var.historizing);
            if let Some(value) = value {
                var.value = value;
            }
        }
        UANode::VariableType(var_type) => {
            var_type.data_type = update.data_type;
            var_type.value_rank = update.value_rank;
            var_type.array_dimensions = array_dimensions;
            if let Some(value) = value {
                var_type.value = value;
            }
        }
        _ => unreachable!("checked above"),
    }
    Ok(())
}

/// カンマ区切りの次元の長さ（空なら省略）
pub(super) fn normalize_array_dimensions(raw: Option<String>) -> Result<Option<String>, EditError> {
    let Some(raw) = raw.filter(|raw| !raw.trim().is_empty()) else {
        return Ok(None);
    };
    let lengths: Option<Vec<String>> = raw
        .split(',')
        .map(|part| part.trim().parse::<u32>().ok().map(|n| n.to_string()))
        .collect();
    lengths
        .map(|lengths| Some(lengths.join(",")))
        .ok_or(EditError::InvalidArrayDimensions(raw))
}

/// DataType の組み込みスカラー型（またはその派生型）の値として、文字列から Variant の XML を作る
fn scalar_value(
    set: &NodeSet,
    library: &ReferenceLibrary,
    data_type: &str,
    value_rank: i32,
    text: &str,
) -> Result<String, EditError> {
    let unsupported = || EditError::UnsupportedValue(data_type.to_string());
    // Scalar(-1) / Any(-2) / ScalarOrOneDimension(-3) だけがスカラー値を持てる
    if !(MIN_VALUE_RANK..=-1).contains(&value_rank) {
        return Err(unsupported());
    }
    let Some(TypeLayout::Scalar { type_name }) = type_layout(set, library, data_type) else {
        return Err(unsupported());
    };
    scalar_value_xml(type_name, text).map_err(EditError::InvalidValue)
}

/// DataType の定義に沿った値として Variant の XML を作る。値の次元は ValueRank に合っていなければならない
fn typed_value(
    set: &NodeSet,
    library: &ReferenceLibrary,
    data_type: &str,
    value_rank: i32,
    value: &Value,
) -> Result<String, EditError> {
    let unsupported = || EditError::UnsupportedValue(data_type.to_string());
    let fits = match value {
        // Scalar(-1) と多次元配列（2 以上）には 1 次元配列を入れられない
        Value::Array { .. } => value_rank != -1 && value_rank <= 1,
        // OneOrMoreDimensions(0) と Any(-2) は 2 次元以上、多次元配列は ValueRank と同じ次元の数
        Value::Matrix { dimensions, .. } => match value_rank {
            0 | -2 => dimensions.len() >= 2,
            rank => usize::try_from(rank).is_ok_and(|rank| rank >= 2 && rank == dimensions.len()),
        },
        Value::Scalar { .. } | Value::Structure { .. } => {
            (MIN_VALUE_RANK..=-1).contains(&value_rank)
        }
    };
    if !fits {
        return Err(unsupported());
    }
    let layout = type_layout(set, library, data_type).ok_or_else(unsupported)?;
    write_value(&layout, value).map_err(|err| match err {
        VariantError::UnsupportedType(_) => unsupported(),
        err => EditError::InvalidValue(err),
    })
}

/// 2 つのノード間の参照関係。NodeSet2.xml では `source` 側に順方向で、
/// または `target` 側に逆方向で（あるいは両方に）記録される
struct Relation {
    source: NodeId,
    reference_type: String,
    is_forward: bool,
    target: NodeId,
}

impl Relation {
    /// `owner` ノードに記録された `reference` が、この関係を表しているか
    fn is_recorded_by(&self, set: &NodeSet, owner: &NodeId, reference: &Reference) -> bool {
        let on_source = owner == &self.source
            && reference.target == self.target
            && reference.is_forward == self.is_forward;
        let on_target = owner == &self.target
            && reference.target == self.source
            && reference.is_forward != self.is_forward;
        (on_source || on_target)
            && same_reference_type(set, &reference.reference_type, &self.reference_type)
    }

    /// 関係を表す記録の位置（ノードの位置, 参照の位置）
    fn records(&self, set: &NodeSet) -> Vec<(usize, usize)> {
        set.nodes
            .iter()
            .enumerate()
            .flat_map(|(node_index, node)| {
                node.base()
                    .references
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| self.is_recorded_by(set, node.node_id(), r))
                    .map(move |(reference_index, _)| (node_index, reference_index))
            })
            .collect()
    }
}

fn add_reference(set: &mut NodeSet, relation: Relation) -> Result<NodeId, EditError> {
    let source_index = node_position(set, &relation.source)?;
    if relation.reference_type.is_empty() {
        return Err(EditError::EmptyReferenceType);
    }
    // この NodeSet が定義している名前空間のノードは実在するものだけを参照先にできる（validate と同じ基準）
    let target = &relation.target;
    let is_local = set
        .nodes
        .iter()
        .any(|n| n.node_id().namespace_index == target.namespace_index);
    if is_local && set.find_node(target).is_none() {
        return Err(EditError::TargetNotFound(target.clone()));
    }
    if !relation.records(set).is_empty() {
        return Err(EditError::DuplicateReference {
            node_id: relation.source,
            reference_type: relation.reference_type,
            target: relation.target,
        });
    }
    let (from, to) = if relation.is_forward {
        (&relation.source, &relation.target)
    } else {
        (&relation.target, &relation.source)
    };
    let notifier = check_event_reference(set, &relation.reference_type, from, to)?;
    if let Some(notifier) = notifier {
        subscribe_to_events(set, &notifier);
    }
    let source = relation.source;
    set.nodes[source_index]
        .base_mut()
        .references
        .push(Reference {
            reference_type: relation.reference_type,
            is_forward: relation.is_forward,
            target: relation.target,
        });
    Ok(source)
}

fn delete_reference(set: &mut NodeSet, relation: Relation) -> Result<NodeId, EditError> {
    if set.find_node(&relation.source).is_none() {
        return Err(EditError::NodeNotFound(relation.source));
    }
    let records = relation.records(set);
    if records.is_empty() {
        return Err(EditError::ReferenceNotFound {
            node_id: relation.source,
            reference_type: relation.reference_type,
            target: relation.target,
        });
    }
    // 後ろから消して、残りの記録の位置をずらさない
    for (node_index, reference_index) in records.into_iter().rev() {
        set.nodes[node_index]
            .base_mut()
            .references
            .remove(reference_index);
    }
    clear_parent_without_link(set, &relation.source, &relation.target);
    clear_parent_without_link(set, &relation.target, &relation.source);
    Ok(relation.source)
}

/// `child` の ParentNodeId が `parent` を指しているのに、両者をつなぐ参照が残っていなければ外す
fn clear_parent_without_link(set: &mut NodeSet, child: &NodeId, parent: &NodeId) {
    let refers_to =
        |node: &UANode, target: &NodeId| node.base().references.iter().any(|r| &r.target == target);
    let linked = set.nodes.iter().any(|node| {
        (node.node_id() == child && refers_to(node, parent))
            || (node.node_id() == parent && refers_to(node, child))
    });
    if linked {
        return;
    }
    for node in set.nodes.iter_mut().filter(|n| n.node_id() == child) {
        if let Some(parent_node_id) = parent_node_id_mut(node) {
            if parent_node_id.as_ref() == Some(parent) {
                *parent_node_id = None;
            }
        }
    }
}

/// 名前空間内で最大の数値 Identifier + 1（未使用なら 1）。最大の番号が使われていれば、空いている最小の番号
pub(super) fn next_numeric_node_id(set: &NodeSet, namespace_index: u16) -> NodeId {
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
    match max.checked_add(1) {
        Some(next) => NodeId::numeric(namespace_index, next),
        None => NodeIdAllocator::new(set).next(namespace_index),
    }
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
    let parent_node_id = parent.as_ref().map(|link| link.node_id.clone());
    insert_node(
        set,
        node_class,
        browse_name,
        node_id.clone(),
        parent,
        parent_node_id,
    );
    Ok(node_id)
}

/// 最上位ノードの親（参照型, ns=0 の数値 NodeId）
pub(super) fn top_level_parent(node_class: NodeClass) -> Option<(&'static str, u32)> {
    match node_class {
        NodeClass::Object | NodeClass::Variable => Some((ORGANIZES, OBJECTS_FOLDER_ID)),
        NodeClass::ObjectType => Some((HAS_SUBTYPE, BASE_OBJECT_TYPE_ID)),
        NodeClass::VariableType => Some((HAS_SUBTYPE, BASE_DATA_VARIABLE_TYPE_ID)),
        NodeClass::DataType => Some((HAS_SUBTYPE, STRUCTURE_ID)),
        NodeClass::ReferenceType => Some((HAS_SUBTYPE, NON_HIERARCHICAL_REFERENCES_ID)),
        NodeClass::Method => None,
    }
}

/// 標準ノードセット（NodeSet 外）の親の下にノードを追加する。ParentNodeId は付けない
fn add_top_level_node(
    set: &mut NodeSet,
    node_class: NodeClass,
    browse_name: QualifiedName,
) -> Result<NodeId, EditError> {
    let (reference_type, parent_id) =
        top_level_parent(node_class).ok_or(EditError::NoTopLevelPlacement(node_class))?;
    let node_id = next_numeric_node_id(set, browse_name.namespace_index);
    let parent = ParentLink {
        node_id: ns0(parent_id),
        reference_type: reference_type.into(),
    };
    insert_node(
        set,
        node_class,
        browse_name,
        node_id.clone(),
        Some(parent),
        None,
    );
    Ok(node_id)
}

/// 親への逆方向参照と既定の TypeDefinition を付けてノードを追加し、追加したノードを返す
/// （NodeId の重複は呼び出し側で確認済み）
pub(super) fn insert_node(
    set: &mut NodeSet,
    node_class: NodeClass,
    browse_name: QualifiedName,
    node_id: NodeId,
    parent: Option<ParentLink>,
    parent_node_id: Option<NodeId>,
) -> &mut UANode {
    let mut base = NodeBase::new(node_id, browse_name);
    let is_property = parent.as_ref().is_some_and(|link| {
        set.resolve_node_id(&link.reference_type) == Ok(ns0(HAS_PROPERTY_ID))
            || link.reference_type.trim() == HAS_PROPERTY
    });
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
    set.nodes.last_mut().expect("the node was just pushed")
}

/// `insert_node` が付けた既定の TypeDefinition を `target` に差し替える
pub(super) fn set_type_definition(node: &mut UANode, target: NodeId) {
    if let Some(reference) = node
        .base_mut()
        .references
        .iter_mut()
        .find(|r| r.is_forward && r.reference_type == HAS_TYPE_DEFINITION)
    {
        reference.target = target;
    }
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
            minimum_sampling_interval: None,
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

pub(super) fn parent_node_id_mut(node: &mut UANode) -> Option<&mut Option<NodeId>> {
    match node {
        UANode::Object(n) => Some(&mut n.parent_node_id),
        UANode::Variable(n) => Some(&mut n.parent_node_id),
        UANode::Method(n) => Some(&mut n.parent_node_id),
        _ => None,
    }
}

/// 最初に見つかったノードを削除する。同じ NodeId のノードが残らない場合のみ、それを指す参照も取り除く
pub(super) fn delete_node(set: &mut NodeSet, node_id: &NodeId) -> Result<(), EditError> {
    let index = node_position(set, node_id)?;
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
#[derive(Debug, Clone, PartialEq, Serialize)]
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
    /// 参照用に読み込んだ NodeSet と、そこから使える型
    pub references: ReferenceView,
}

impl EditorView {
    pub fn new(editor: &NodeSetEditor, focus_node_id: Option<NodeId>) -> Self {
        Self::with_references(editor, focus_node_id, &ReferenceLibrary::default())
    }

    /// 参照用 NodeSet を `editor` の NodeSet から見た形で加え、その型も使って検証する
    pub fn with_references(
        editor: &NodeSetEditor,
        focus_node_id: Option<NodeId>,
        library: &ReferenceLibrary,
    ) -> Self {
        Self {
            overview: NodeSetOverview::with_references(editor.set().clone(), library),
            can_undo: editor.can_undo(),
            can_redo: editor.can_redo(),
            dirty: editor.is_dirty(),
            dropped_content: editor.dropped_content().to_vec(),
            focus_node_id,
            references: library.view(editor.set()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{method_arguments, Argument, Reference, UANode, UAVariable};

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
    fn changes_the_type_definition_an_inserted_node_was_given() {
        let mut set = NodeSet::default();
        let parent = ParentLink {
            node_id: NodeId::numeric(0, 85),
            reference_type: "Organizes".into(),
        };
        let id = NodeId::numeric(1, 1);
        let inserted = insert_node(
            &mut set,
            NodeClass::Object,
            QualifiedName::new(1, "Motor"),
            id.clone(),
            Some(parent),
            None,
        );
        assert_eq!(inserted.node_id(), &id);
        set_type_definition(inserted, NodeId::numeric(0, 61));
        assert_eq!(set.nodes.len(), 1);
        assert_eq!(
            set.nodes[0].base().references,
            [
                reference("Organizes", false, NodeId::numeric(0, 85)),
                reference("HasTypeDefinition", true, NodeId::numeric(0, 61)),
            ]
        );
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
    fn edits_several_nodes_as_one_step() {
        let mut editor = editor();
        let objects = NodeId::numeric(0, 85);
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "duplicateNodes", "nodeIds": ["ns=1;i=1001", "ns=1;i=1002"]
        }))
        .unwrap();
        let focus = editor.apply(edit).unwrap().unwrap();
        assert_eq!(editor.set().nodes.len(), 4);
        assert!(editor.set().find_node(&focus).is_some());

        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "moveNodes", "nodeIds": ["ns=1;i=1002"],
            "parent": { "nodeId": "i=85", "referenceType": "Organizes" }
        }))
        .unwrap();
        assert_eq!(editor.apply(edit), Ok(Some(temperature())));
        assert!(find(&editor, &temperature())
            .base()
            .references
            .iter()
            .any(|r| r.target == objects && !r.is_forward));

        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "deleteNodes", "nodeIds": ["ns=1;i=1001", "ns=1;i=1002", "ns=1;i=1001"]
        }))
        .unwrap();
        assert_eq!(editor.apply(edit), Ok(None));
        assert_eq!(editor.set().nodes.len(), 2);
        // まとめた編集は 1 回で取り消せる
        editor.undo().unwrap();
        assert_eq!(editor.set().nodes.len(), 4);
        assert!(editor.set().find_node(&device()).is_some());

        // 途中で失敗すれば何も変えない
        let before = editor.set().clone();
        assert_eq!(
            editor.apply(Edit::DeleteNodes {
                node_ids: vec![device(), NodeId::numeric(1, 9999)]
            }),
            Err(EditError::NodeNotFound(NodeId::numeric(1, 9999)))
        );
        assert_eq!(editor.set(), &before);
        assert_eq!(
            editor.apply(Edit::DeleteNodes { node_ids: vec![] }),
            Err(EditError::EmptySelection)
        );
        assert_eq!(
            EditError::EmptySelection.to_string(),
            "No nodes are selected"
        );
    }

    #[test]
    fn moves_nodes_into_a_parent_choosing_the_reference() {
        let mut editor = editor();
        let objects = NodeId::numeric(0, 85);
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "moveNodesInto", "nodeIds": ["ns=1;i=1002"], "parent": "i=85"
        }))
        .unwrap();
        assert_eq!(editor.apply(edit), Ok(Some(temperature())));
        assert!(find(&editor, &temperature())
            .base()
            .references
            .iter()
            .any(|r| r.target == objects && !r.is_forward));
        assert_eq!(
            editor.apply(Edit::MoveNodesInto {
                node_ids: vec![],
                parent: objects
            }),
            Err(EditError::EmptySelection)
        );
    }

    #[test]
    fn changes_and_renumbers_node_ids_as_one_step_each() {
        let mut editor = editor();
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "changeNodeId", "nodeId": "ns=1;i=1001", "newNodeId": "ns=1;s=Device"
        }))
        .unwrap();
        let device_by_name = NodeId::parse("ns=1;s=Device").unwrap();
        assert_eq!(editor.apply(edit), Ok(Some(device_by_name.clone())));
        assert_eq!(
            find(&editor, &temperature()).base().references[0].target,
            device_by_name
        );
        editor.undo().unwrap();
        assert!(editor.set().find_node(&device()).is_some());

        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "renumberNodes", "nodeIds": ["ns=1;i=1001"], "first": "ns=1;i=5000"
        }))
        .unwrap();
        assert_eq!(editor.apply(edit), Ok(Some(NodeId::numeric(1, 5000))));
        assert!(editor.set().find_node(&NodeId::numeric(1, 5001)).is_some());
        editor.undo().unwrap();
        assert!(editor.set().find_node(&temperature()).is_some());
        assert_eq!(
            editor.apply(Edit::ChangeNodeId {
                node_id: device(),
                new_node_id: temperature()
            }),
            Err(EditError::DuplicateNodeId(temperature()))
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

        for (kind, expected) in [
            (
                "addReference",
                add_reference(&device(), "Organizes", false, NodeId::numeric(0, 85)),
            ),
            (
                "deleteReference",
                delete_reference(&device(), "Organizes", false, NodeId::numeric(0, 85)),
            ),
        ] {
            let edit: Edit = serde_json::from_value(serde_json::json!({
                "type": kind,
                "nodeId": "ns=1;i=1001",
                "referenceType": "Organizes",
                "isForward": false,
                "target": "i=85"
            }))
            .unwrap();
            assert_eq!(edit, expected);
        }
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
        assert_eq!(
            EditError::TargetNotFound(device()).to_string(),
            "Target node ns=1;i=1001 was not found"
        );
        assert_eq!(
            EditError::EmptyReferenceType.to_string(),
            "The reference type is empty"
        );
        assert_eq!(
            EditError::DuplicateReference {
                node_id: device(),
                reference_type: "HasComponent".into(),
                target: temperature(),
            }
            .to_string(),
            "ns=1;i=1001 already has a HasComponent reference to ns=1;i=1002"
        );
        assert_eq!(
            EditError::ReferenceNotFound {
                node_id: device(),
                reference_type: "HasComponent".into(),
                target: temperature(),
            }
            .to_string(),
            "ns=1;i=1001 has no HasComponent reference to ns=1;i=1002"
        );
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

    fn add_reference(
        node_id: &NodeId,
        reference_type: &str,
        is_forward: bool,
        target: NodeId,
    ) -> Edit {
        Edit::AddReference {
            node_id: node_id.clone(),
            reference_type: reference_type.into(),
            is_forward,
            target,
        }
    }

    fn delete_reference(
        node_id: &NodeId,
        reference_type: &str,
        is_forward: bool,
        target: NodeId,
    ) -> Edit {
        Edit::DeleteReference {
            node_id: node_id.clone(),
            reference_type: reference_type.into(),
            is_forward,
            target,
        }
    }

    fn pump() -> NodeId {
        NodeId::numeric(1, 1003)
    }

    /// SampleDevice の下に Pump（Object）を足したエディタ
    fn editor_with_pump() -> NodeSetEditor {
        let mut editor = editor();
        editor
            .apply(add(
                NodeClass::Object,
                "1:Pump",
                Some((&device(), "Organizes")),
            ))
            .unwrap();
        editor
    }

    #[test]
    fn adds_a_reference_to_the_source_node() {
        let mut editor = editor_with_pump();
        let focus = editor
            .apply(add_reference(&pump(), "HasComponent", true, temperature()))
            .unwrap();
        assert_eq!(focus, Some(pump()));
        assert_eq!(
            find(&editor, &pump()).base().references.last(),
            Some(&reference("HasComponent", true, temperature()))
        );

        editor
            .apply(add_reference(
                &temperature(),
                "HasEventSource",
                false,
                pump(),
            ))
            .unwrap();
        assert_eq!(
            find(&editor, &temperature()).base().references.last(),
            Some(&reference("HasEventSource", false, pump()))
        );
    }

    #[test]
    fn adds_references_to_nodes_outside_the_nodeset() {
        let mut editor = editor();
        let objects = NodeId::numeric(0, 85);
        editor
            .apply(add_reference(
                &temperature(),
                "Organizes",
                false,
                objects.clone(),
            ))
            .unwrap();
        assert_eq!(
            find(&editor, &temperature()).base().references.last(),
            Some(&reference("Organizes", false, objects))
        );
    }

    #[test]
    fn rejects_invalid_references_without_changing_state() {
        let mut editor = editor();
        let missing = NodeId::numeric(1, 9999);
        let cases = [
            (
                add_reference(&missing, "Organizes", true, device()),
                EditError::NodeNotFound(missing.clone()),
            ),
            (
                add_reference(&device(), "Organizes", true, missing.clone()),
                EditError::TargetNotFound(missing.clone()),
            ),
            (
                add_reference(&device(), "  ", true, temperature()),
                EditError::EmptyReferenceType,
            ),
            // Temperature が記録している逆方向の HasComponent と同じ関係
            (
                add_reference(&device(), "HasComponent", true, temperature()),
                EditError::DuplicateReference {
                    node_id: device(),
                    reference_type: "HasComponent".into(),
                    target: temperature(),
                },
            ),
            // 同じノードにすでにある参照（標準参照型は名前と NodeId のどちらでも同じとみなす）
            (
                add_reference(&device(), "i=40", true, NodeId::numeric(0, 58)),
                EditError::DuplicateReference {
                    node_id: device(),
                    reference_type: "i=40".into(),
                    target: NodeId::numeric(0, 58),
                },
            ),
            (
                delete_reference(&missing, "Organizes", true, device()),
                EditError::NodeNotFound(missing.clone()),
            ),
            (
                delete_reference(&device(), "HasProperty", true, temperature()),
                EditError::ReferenceNotFound {
                    node_id: device(),
                    reference_type: "HasProperty".into(),
                    target: temperature(),
                },
            ),
        ];
        for (edit, expected) in cases {
            assert_eq!(editor.apply(edit.clone()), Err(expected), "{edit:?}");
        }
        assert_eq!(editor.set().nodes.len(), 2);
        assert!(!editor.can_undo());
    }

    #[test]
    fn deletes_a_reference_recorded_on_either_end() {
        // Temperature が記録している参照を、Temperature 側から消す
        let mut editor = editor();
        let focus = editor
            .apply(delete_reference(
                &temperature(),
                "HasComponent",
                false,
                device(),
            ))
            .unwrap();
        assert_eq!(focus, Some(temperature()));
        assert_eq!(
            find(&editor, &temperature()).base().references,
            vec![reference("HasTypeDefinition", true, NodeId::numeric(0, 63))]
        );

        // 同じ関係を、記録していない SampleDevice 側から消す
        let mut editor = self::editor();
        editor
            .apply(delete_reference(
                &device(),
                "HasComponent",
                true,
                temperature(),
            ))
            .unwrap();
        assert_eq!(
            find(&editor, &temperature()).base().references,
            vec![reference("HasTypeDefinition", true, NodeId::numeric(0, 63))]
        );
    }

    #[test]
    fn deletes_both_records_of_a_reference() {
        // 両端に記録された同じ関係（NodeSet2.xml ではよくある）をまとめて消す
        let mut set = editor().set().clone();
        set.nodes[0]
            .base_mut()
            .references
            .push(reference("i=47", true, temperature()));
        let mut editor = NodeSetEditor::new(set);
        editor
            .apply(delete_reference(&device(), "i=47", true, temperature()))
            .unwrap();
        assert_eq!(
            find(&editor, &device()).base().references,
            vec![
                reference("Organizes", false, NodeId::numeric(0, 85)),
                reference("HasTypeDefinition", true, NodeId::numeric(0, 58)),
            ]
        );
        assert_eq!(
            find(&editor, &temperature()).base().references,
            vec![reference("HasTypeDefinition", true, NodeId::numeric(0, 63))]
        );
    }

    #[test]
    fn clears_the_parent_node_id_when_no_reference_to_the_parent_remains() {
        let mut editor = editor_with_pump();
        editor
            .apply(add_reference(&device(), "HasNotifier", true, pump()))
            .unwrap();
        editor
            .apply(delete_reference(&pump(), "Organizes", false, device()))
            .unwrap();
        let parent_of_pump = |editor: &NodeSetEditor| match find(editor, &pump()) {
            UANode::Object(object) => object.parent_node_id.clone(),
            _ => unreachable!(),
        };
        assert_eq!(
            parent_of_pump(&editor),
            Some(device()),
            "HasNotifier still links them"
        );

        editor
            .apply(delete_reference(&device(), "HasNotifier", true, pump()))
            .unwrap();
        assert_eq!(parent_of_pump(&editor), None);

        editor.undo().unwrap();
        assert_eq!(parent_of_pump(&editor), Some(device()));
    }

    fn add_top_level(class: NodeClass, name: &str) -> Edit {
        Edit::AddTopLevelNode {
            node_class: class,
            browse_name: QualifiedName::parse(name).unwrap(),
            supertype: None,
        }
    }

    #[test]
    fn adds_top_level_nodes_under_the_standard_parents() {
        let mut editor = NodeSetEditor::new(crate::domain::new_nodeset("urn:boiler").unwrap());
        let cases = [
            (
                NodeClass::Object,
                "1:Boiler",
                vec![
                    reference("Organizes", false, NodeId::numeric(0, 85)),
                    reference("HasTypeDefinition", true, NodeId::numeric(0, 58)),
                ],
            ),
            (
                NodeClass::Variable,
                "1:Pressure",
                vec![
                    reference("Organizes", false, NodeId::numeric(0, 85)),
                    reference("HasTypeDefinition", true, NodeId::numeric(0, 63)),
                ],
            ),
            (
                NodeClass::ObjectType,
                "1:BoilerType",
                vec![reference("HasSubtype", false, NodeId::numeric(0, 58))],
            ),
            (
                NodeClass::VariableType,
                "1:PressureType",
                vec![reference("HasSubtype", false, NodeId::numeric(0, 63))],
            ),
            (
                NodeClass::DataType,
                "1:BoilerStatus",
                vec![reference("HasSubtype", false, NodeId::numeric(0, 22))],
            ),
            (
                NodeClass::ReferenceType,
                "1:Heats",
                vec![reference("HasSubtype", false, NodeId::numeric(0, 32))],
            ),
        ];
        for (i, (class, name, references)) in cases.into_iter().enumerate() {
            let focus = editor.apply(add_top_level(class, name)).unwrap();
            let expected_id = NodeId::numeric(1, i as u32 + 1);
            assert_eq!(focus, Some(expected_id.clone()), "{class:?}");
            let node = find(&editor, &expected_id);
            assert_eq!(node.node_class(), class);
            assert_eq!(node.base().references, references, "{class:?}");
        }
        assert!(matches!(
            find(&editor, &NodeId::numeric(1, 1)),
            UANode::Object(object) if object.parent_node_id.is_none()
        ));
        let roots = crate::domain::build_tree(editor.set());
        assert_eq!(roots.len(), 6, "every top-level node is a root of the tree");
    }

    #[test]
    fn adds_a_top_level_type_under_the_chosen_supertype() {
        let mut editor = NodeSetEditor::new(crate::domain::new_nodeset("urn:boiler").unwrap());
        let base_event_type = NodeId::numeric(0, 2041);
        let focus = editor
            .apply(Edit::AddTopLevelNode {
                node_class: NodeClass::ObjectType,
                browse_name: QualifiedName::parse("1:OverheatEventType").unwrap(),
                supertype: Some(base_event_type.clone()),
            })
            .unwrap()
            .unwrap();
        assert_eq!(
            find(&editor, &focus).base().references,
            vec![reference("HasSubtype", false, base_event_type)]
        );
        // インスタンスには上位の型を付けられず、失敗したら何も追加しない
        assert_eq!(
            editor.apply(Edit::AddTopLevelNode {
                node_class: NodeClass::Object,
                browse_name: QualifiedName::parse("1:Boiler").unwrap(),
                supertype: Some(focus.clone()),
            }),
            Err(EditError::NotATypeNode(NodeId::numeric(1, 2)))
        );
        assert_eq!(editor.set().nodes.len(), 1);
    }

    #[test]
    fn changes_the_supertype_and_undoes_it() {
        let mut editor = NodeSetEditor::new(crate::domain::new_nodeset("urn:boiler").unwrap());
        let machine = editor
            .apply(add_top_level(NodeClass::ObjectType, "1:MachineType"))
            .unwrap()
            .unwrap();
        let pump = editor
            .apply(add_top_level(NodeClass::ObjectType, "1:PumpType"))
            .unwrap()
            .unwrap();
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "changeSupertype", "nodeId": pump.to_string(), "supertype": machine.to_string()
        }))
        .unwrap();
        assert_eq!(editor.apply(edit), Ok(Some(pump.clone())));
        assert_eq!(
            find(&editor, &pump).base().references,
            vec![reference("HasSubtype", false, machine.clone())]
        );
        assert_eq!(
            editor.apply(Edit::ChangeSupertype {
                node_id: machine.clone(),
                supertype: pump.clone(),
            }),
            Err(EditError::SupertypeCycle(machine))
        );
        editor.undo().unwrap();
        assert_eq!(
            find(&editor, &pump).base().references,
            vec![reference("HasSubtype", false, NodeId::numeric(0, 58))]
        );
    }

    #[test]
    fn methods_cannot_be_added_at_the_top_level() {
        let mut editor = editor();
        assert_eq!(
            editor.apply(add_top_level(NodeClass::Method, "1:Start")),
            Err(EditError::NoTopLevelPlacement(NodeClass::Method))
        );
        assert_eq!(
            EditError::NoTopLevelPlacement(NodeClass::Method).to_string(),
            "Method nodes cannot be added at the top level"
        );
        assert!(!editor.can_undo());
    }

    #[test]
    fn deserializes_top_level_additions() {
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "addTopLevelNode", "nodeClass": "ObjectType", "browseName": "1:BoilerType"
        }))
        .unwrap();
        assert_eq!(edit, add_top_level(NodeClass::ObjectType, "1:BoilerType"));
    }

    #[test]
    fn deserializes_instantiation() {
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "instantiate", "typeId": "ns=1;i=1001", "browseName": "1:Boiler1",
            "parent": { "nodeId": "ns=1;i=5000", "referenceType": "HasComponent" }
        }))
        .unwrap();
        assert_eq!(
            edit,
            Edit::Instantiate {
                type_id: NodeId::numeric(1, 1001),
                browse_name: Some(QualifiedName::parse("1:Boiler1").unwrap()),
                parent: Some(ParentLink {
                    node_id: NodeId::numeric(1, 5000),
                    reference_type: "HasComponent".into(),
                }),
            }
        );
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "instantiate", "typeId": "ns=1;i=1001", "browseName": "1:Boiler1"
        }))
        .unwrap();
        assert!(matches!(edit, Edit::Instantiate { parent: None, .. }));
    }

    #[test]
    fn instantiates_an_add_in_under_its_default_browse_name() {
        let xml = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd" xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd">
  <NamespaceUris><Uri>urn:vendor</Uri></NamespaceUris>
  <UAObjectType NodeId="ns=1;i=1" BrowseName="1:IdentificationType">
    <DisplayName>IdentificationType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=2" BrowseName="DefaultInstanceBrowseName" ParentNodeId="ns=1;i=1" DataType="QualifiedName">
    <DisplayName>DefaultInstanceBrowseName</DisplayName>
    <References><Reference ReferenceType="HasProperty" IsForward="false">ns=1;i=1</Reference></References>
    <Value><uax:QualifiedName><uax:NamespaceIndex>1</uax:NamespaceIndex><uax:Name>Identification</uax:Name></uax:QualifiedName></Value>
  </UAVariable>
  <UAObjectType NodeId="ns=1;i=3" BrowseName="1:PumpType">
    <DisplayName>PumpType</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference></References>
  </UAObjectType>
  <UAObject NodeId="ns=1;i=4" BrowseName="1:Pump1">
    <DisplayName>Pump1</DisplayName>
    <References>
      <Reference ReferenceType="Organizes" IsForward="false">i=85</Reference>
      <Reference ReferenceType="HasTypeDefinition">ns=1;i=3</Reference>
    </References>
  </UAObject>
</UANodeSet>"#;
        let mut editor = NodeSetEditor::new(crate::xml::read_nodeset(xml).unwrap());
        let pump = NodeId::numeric(1, 4);
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "instantiate", "typeId": "ns=1;i=1",
            "parent": { "nodeId": "ns=1;i=4", "referenceType": "HasAddIn" }
        }))
        .unwrap();
        let add_in = editor.apply(edit).unwrap().unwrap();
        let node = find(&editor, &add_in);
        assert_eq!(node.base().browse_name.to_string(), "1:Identification");
        assert_eq!(
            node.base().references[0],
            reference("HasAddIn", false, pump.clone())
        );
        // AddIn は親の子としてツリーに並び、保存する NodeSet には HasAddIn の Alias が入る
        let tree = crate::domain::build_tree(editor.set());
        let pump_item = tree
            .iter()
            .find(|item| editor.set().nodes[item.index].node_id() == &pump)
            .unwrap();
        assert_eq!(pump_item.children.len(), 1);
        let saved = crate::domain::with_standard_aliases(editor.set());
        assert_eq!(
            saved.resolve_node_id("HasAddIn"),
            Ok(NodeId::numeric(0, 17604))
        );

        // 既定の BrowseName が無い型は、名前を省略できない
        assert_eq!(
            editor.apply(Edit::Instantiate {
                type_id: NodeId::numeric(1, 3),
                browse_name: None,
                parent: None,
            }),
            Err(EditError::NoDefaultBrowseName(NodeId::numeric(1, 3)))
        );
    }

    #[test]
    fn sets_the_event_notifier_of_objects_and_whether_methods_are_executable() {
        let mut editor = editor();
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "setEventNotifier", "nodeId": device().to_string(), "eventNotifier": 5
        }))
        .unwrap();
        assert_eq!(editor.apply(edit), Ok(Some(device())));
        assert!(matches!(
            find(&editor, &device()),
            UANode::Object(object) if object.event_notifier == 5
        ));
        assert_eq!(
            editor.apply(Edit::SetEventNotifier {
                node_id: temperature(),
                event_notifier: 1,
            }),
            Err(EditError::NotAnObject(temperature()))
        );
        assert_eq!(
            editor.apply(Edit::SetEventNotifier {
                node_id: NodeId::numeric(1, 9),
                event_notifier: 1,
            }),
            Err(EditError::NodeNotFound(NodeId::numeric(1, 9)))
        );

        let start = editor
            .apply(add(
                NodeClass::Method,
                "1:Start",
                Some((&device(), "HasComponent")),
            ))
            .unwrap()
            .unwrap();
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "setExecutable", "nodeId": start.to_string(), "executable": false
        }))
        .unwrap();
        assert_eq!(editor.apply(edit), Ok(Some(start.clone())));
        assert!(matches!(
            find(&editor, &start),
            UANode::Method(method) if !method.executable
        ));
        assert_eq!(
            editor.apply(Edit::SetExecutable {
                node_id: device(),
                executable: true,
            }),
            Err(EditError::NotAMethod(device()))
        );
        editor.undo().unwrap();
        assert!(matches!(
            find(&editor, &start),
            UANode::Method(method) if method.executable
        ));
    }

    #[test]
    fn instantiates_a_type_and_can_undo_it() {
        let mut editor = editor();
        let pump_type = editor
            .apply(add_top_level(NodeClass::ObjectType, "1:PumpType"))
            .unwrap()
            .unwrap();
        let before = editor.set().nodes.len();
        let focus = editor
            .apply(Edit::Instantiate {
                type_id: pump_type.clone(),
                browse_name: Some(QualifiedName::parse("1:Pump2").unwrap()),
                parent: None,
            })
            .unwrap()
            .unwrap();
        assert_eq!(editor.set().nodes.len(), before + 1);
        assert!(find(&editor, &focus)
            .base()
            .references
            .iter()
            .any(|r| r.reference_type == "HasTypeDefinition" && r.target == pump_type));
        editor.undo().unwrap();
        assert_eq!(editor.set().nodes.len(), before);
        assert_eq!(
            EditError::NotAType(device()).to_string(),
            "Node ns=1;i=1001 is not an ObjectType or VariableType"
        );
        assert_eq!(
            EditError::AbstractType(pump_type.clone()).to_string(),
            format!("{pump_type} is an abstract type and cannot be instantiated")
        );
    }

    #[test]
    fn duplicates_and_moves_nodes_and_can_undo_it() {
        let mut editor = editor();
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "duplicateNode", "nodeId": "ns=1;i=1001"
        }))
        .unwrap();
        let copy = editor.apply(edit).unwrap().unwrap();
        assert_eq!(copy, NodeId::numeric(1, 1003));
        assert_eq!(
            find(&editor, &copy).base().browse_name.to_string(),
            "1:SampleDevice_Copy"
        );
        assert_eq!(editor.set().nodes.len(), 4, "the device and its variable");

        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "moveNode", "nodeId": "ns=1;i=1002",
            "parent": { "nodeId": "ns=1;i=1003", "referenceType": "HasComponent" }
        }))
        .unwrap();
        assert_eq!(editor.apply(edit).unwrap(), Some(temperature()));
        assert!(find(&editor, &temperature())
            .base()
            .references
            .iter()
            .any(|r| !r.is_forward && r.target == copy));

        editor.undo().unwrap();
        assert!(find(&editor, &temperature())
            .base()
            .references
            .iter()
            .any(|r| !r.is_forward && r.target == device()));
        editor.undo().unwrap();
        assert_eq!(editor.set().nodes.len(), 2);
    }

    #[test]
    fn adds_nodes_from_csv_and_can_undo_it() {
        let mut editor = editor();
        let csv =
            "NodeClass,BrowseName,Parent\nVariable,1:Pressure,ns=1;i=1001\nMethod,1:Lonely,\n";
        assert_eq!(
            editor.add_csv_nodes(csv).unwrap(),
            Some(NodeId::numeric(1, 1003))
        );
        assert_eq!(editor.set().nodes.len(), 3);
        assert_eq!(
            editor.add_csv_nodes("NodeClass,BrowseName\nMethod,1:Lonely\n"),
            Err(EditError::NoNodesToAdd)
        );
        assert_eq!(
            editor.add_csv_nodes("NodeClass\nObject\n"),
            Err(EditError::Csv(CsvError::MissingColumn("BrowseName")))
        );
        editor.undo().unwrap();
        assert_eq!(editor.set().nodes.len(), 2);
    }

    #[test]
    fn assigns_node_ids_from_a_model_compiler_csv_and_can_undo_it() {
        let mut editor = editor();
        assert_eq!(
            editor.assign_node_ids("SampleDevice_Temperature,5,Variable\n"),
            Ok(1)
        );
        assert!(editor.set().find_node(&NodeId::numeric(1, 5)).is_some());
        assert_eq!(
            editor.assign_node_ids("SampleDevice_Temperature,5,Variable\n"),
            Err(EditError::NoNodeIdsToAssign)
        );
        editor.undo().unwrap();
        assert!(editor.set().find_node(&temperature()).is_some());
    }

    #[test]
    fn imports_nodes_from_another_nodeset_and_can_undo_it() {
        let mut editor = editor();
        let source = crate::xml::read_nodeset(MINIMAL).unwrap();
        let imported = editor
            .import_nodes(&source, &ReferenceLibrary::default(), &[device()], None)
            .unwrap();
        assert_eq!(imported, Some(NodeId::numeric(1, 1003)));
        assert_eq!(editor.set().nodes.len(), 4);
        assert!(editor.is_dirty());

        assert_eq!(
            editor.import_nodes(&source, &ReferenceLibrary::default(), &[], None),
            Err(EditError::EmptySelection)
        );
        editor.undo().unwrap();
        assert_eq!(editor.set().nodes.len(), 2);
    }

    #[test]
    fn deserializes_method_argument_updates() {
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "updateMethodArguments", "nodeId": "ns=1;i=7", "direction": "input",
            "arguments": [{ "name": "Speed", "dataType": "Double", "valueRank": -1 }]
        }))
        .unwrap();
        assert_eq!(
            edit,
            Edit::UpdateMethodArguments {
                node_id: NodeId::numeric(1, 7),
                direction: ArgumentDirection::Input,
                arguments: vec![Argument::new("Speed", "Double")],
            }
        );
    }

    #[test]
    fn updates_method_arguments_and_can_undo_it() {
        let mut editor = editor();
        let method = editor
            .apply(Edit::AddNode {
                node_class: NodeClass::Method,
                browse_name: QualifiedName::parse("1:Start").unwrap(),
                node_id: None,
                parent: Some(ParentLink {
                    node_id: device(),
                    reference_type: "HasComponent".into(),
                }),
            })
            .unwrap()
            .unwrap();
        let focus = editor
            .apply(Edit::UpdateMethodArguments {
                node_id: method.clone(),
                direction: ArgumentDirection::Output,
                arguments: vec![Argument::new("Started", "Boolean")],
            })
            .unwrap();
        assert_eq!(focus, Some(method.clone()));
        assert_eq!(
            method_arguments(editor.set(), &method).output,
            Some(vec![Argument::new("Started", "i=1")])
        );
        editor.undo().unwrap();
        assert_eq!(method_arguments(editor.set(), &method).output, Some(vec![]));
        assert_eq!(
            editor.apply(Edit::UpdateMethodArguments {
                node_id: device(),
                direction: ArgumentDirection::Input,
                arguments: vec![],
            }),
            Err(EditError::NotAMethod(device()))
        );
        assert_eq!(
            EditError::NotAMethod(device()).to_string(),
            "Node ns=1;i=1001 is not a Method"
        );
        assert_eq!(
            EditError::EmptyArgumentName.to_string(),
            "An argument has no name"
        );
        assert_eq!(
            EditError::DuplicateArgumentName("Speed".into()).to_string(),
            "There is more than one argument named Speed"
        );
        assert_eq!(
            EditError::InvalidDataType("Speedy".into()).to_string(),
            "DataType Speedy is not a NodeId, an alias or a built-in type"
        );
    }

    #[test]
    fn deserializes_definition_updates() {
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "updateDataTypeDefinition", "nodeId": "ns=1;i=7",
            "fields": [{ "name": "X", "dataType": "Double", "valueRank": -1 }]
        }))
        .unwrap();
        let mut x = DataTypeField::new("X");
        x.data_type = "Double".into();
        assert_eq!(
            edit,
            Edit::UpdateDataTypeDefinition {
                node_id: NodeId::numeric(1, 7),
                fields: vec![x],
            }
        );
    }

    #[test]
    fn updates_data_type_definitions_and_can_undo_it() {
        let mut editor = editor();
        let point = editor
            .apply(add_top_level(NodeClass::DataType, "1:PointType"))
            .unwrap()
            .unwrap();
        let focus = editor
            .apply(Edit::UpdateDataTypeDefinition {
                node_id: point.clone(),
                fields: vec![DataTypeField::new("X")],
            })
            .unwrap();
        assert_eq!(focus, Some(point.clone()));
        let fields = |editor: &NodeSetEditor| match find(editor, &point) {
            UANode::DataType(data_type) => data_type.definition.clone().map(|d| d.fields.len()),
            other => panic!("{other:?}"),
        };
        assert_eq!(fields(&editor), Some(1));
        editor.undo().unwrap();
        assert_eq!(fields(&editor), None);
        let messages = [
            (
                EditError::NotADataType(device()),
                "Node ns=1;i=1001 is not a DataType",
            ),
            (
                EditError::NoDefinition(device()),
                "DataType ns=1;i=1001 is not a Structure, Union, Enumeration or OptionSet",
            ),
            (EditError::EmptyFieldName, "A field has no name"),
            (
                EditError::DuplicateFieldName("X".into()),
                "There is more than one field named X",
            ),
            (
                EditError::MissingFieldValue("X".into()),
                "Field X has no value",
            ),
            (
                EditError::DuplicateFieldValue(2),
                "More than one field has the value 2",
            ),
            (
                EditError::EnumStringsNeedSequentialValues,
                "EnumStrings can only hold the values 0, 1, 2, ... in order",
            ),
        ];
        for (error, message) in messages {
            assert_eq!(error.to_string(), message);
        }
    }

    #[test]
    fn deserializes_model_info_updates() {
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "updateModelInfo",
            "namespaceUris": ["urn:a"],
            "models": [{ "modelUri": "urn:a", "version": "1.0.0" }]
        }))
        .unwrap();
        let mut model = ModelTableEntry::new("urn:a");
        model.version = Some("1.0.0".into());
        assert_eq!(
            edit,
            Edit::UpdateModelInfo {
                namespace_uris: vec!["urn:a".into()],
                models: vec![model],
            }
        );
    }

    #[test]
    fn updates_the_model_info_and_can_undo_it() {
        let mut editor = editor();
        let before = editor.set().clone();
        let namespaces = vec![before.namespace_uris[0].clone(), "urn:extra".into()];
        let focus = editor
            .apply(Edit::UpdateModelInfo {
                namespace_uris: namespaces.clone(),
                models: vec![ModelTableEntry::new(namespaces[0].clone())],
            })
            .unwrap();
        assert_eq!(focus, None);
        assert_eq!(editor.set().namespace_uris, namespaces);
        assert_eq!(editor.set().models.len(), 1);
        editor.undo().unwrap();
        assert_eq!(editor.set(), &before);
        let messages = [
            (
                EditError::DuplicateNamespaceUri("urn:a".into()),
                "There is more than one namespace urn:a",
            ),
            (
                EditError::NamespaceInUse {
                    index: 2,
                    uri: "urn:a".into(),
                },
                "Namespace 2 (urn:a) is still in use and cannot be removed",
            ),
            (EditError::EmptyModelUri, "A model has no URI"),
            (
                EditError::UnknownModelUri("urn:a".into()),
                "Model urn:a is not one of the namespaces of the NodeSet",
            ),
            (
                EditError::DuplicateModelUri("urn:a".into()),
                "There is more than one model urn:a",
            ),
            (
                EditError::InvalidPublicationDate("soon".into()),
                "soon is not a date and time such as 2026-07-30T00:00:00Z",
            ),
            (
                EditError::InvalidNamespaceUri(NewNodeSetError::EmptyNamespaceUri),
                "The namespace URI is empty",
            ),
        ];
        for (error, message) in messages {
            assert_eq!(error.to_string(), message);
        }
    }

    fn update_variable(node_id: &NodeId, data_type: &str, value: ValueEdit) -> Edit {
        Edit::UpdateVariable {
            node_id: node_id.clone(),
            data_type: data_type.into(),
            value_rank: -1,
            array_dimensions: None,
            access_level: Some(3),
            user_access_level: Some(1),
            historizing: Some(true),
            value,
        }
    }

    fn variable(editor: &NodeSetEditor, node_id: &NodeId) -> UAVariable {
        match find(editor, node_id) {
            UANode::Variable(variable) => variable.clone(),
            other => panic!("expected a variable, found {other:?}"),
        }
    }

    const TYPES_NS: &str = "http://opcfoundation.org/UA/2008/02/Types.xsd";

    #[test]
    fn updates_variable_attributes_and_sets_a_scalar_value() {
        let mut editor = editor();
        let focus = editor
            .apply(update_variable(
                &temperature(),
                " Float ",
                ValueEdit::Scalar {
                    text: "21.5".into(),
                },
            ))
            .unwrap();
        assert_eq!(focus, Some(temperature()));

        let var = variable(&editor, &temperature());
        assert_eq!(var.data_type, "Float");
        assert_eq!(var.value_rank, -1);
        assert_eq!(var.access_level, 3);
        assert_eq!(var.user_access_level, 1);
        assert!(var.historizing);
        assert_eq!(
            var.value.as_deref(),
            Some(format!(r#"<Float xmlns="{TYPES_NS}">21.5</Float>"#).as_str())
        );
        assert!(editor.can_undo());
    }

    #[test]
    fn resolves_the_data_type_of_a_value_by_alias_or_node_id() {
        let mut editor = NodeSetEditor::new(crate::domain::new_nodeset("urn:boiler").unwrap());
        let id = editor
            .apply(add_top_level(NodeClass::Variable, "1:Count"))
            .unwrap()
            .unwrap();
        for (data_type, element) in [
            ("Int32", "Int32"),
            ("i=7", "UInt32"),
            ("ns=0;i=1", "Boolean"),
        ] {
            let text = if element == "Boolean" { "true" } else { "5" };
            editor
                .apply(update_variable(
                    &id,
                    data_type,
                    ValueEdit::Scalar { text: text.into() },
                ))
                .unwrap();
            assert!(
                variable(&editor, &id)
                    .value
                    .unwrap()
                    .starts_with(&format!("<{element} ")),
                "{data_type}"
            );
        }
    }

    #[test]
    fn keeps_or_clears_the_value() {
        let mut set = editor().set().clone();
        let original = "<uax:Double>1</uax:Double>".to_string();
        if let UANode::Variable(var) = &mut set.nodes[1] {
            var.value = Some(original.clone());
        }
        let mut editor = NodeSetEditor::new(set);

        editor
            .apply(update_variable(&temperature(), "Double", ValueEdit::Keep))
            .unwrap();
        assert_eq!(variable(&editor, &temperature()).value, Some(original));

        editor
            .apply(update_variable(&temperature(), "Double", ValueEdit::Clear))
            .unwrap();
        assert_eq!(variable(&editor, &temperature()).value, None);
    }

    fn with_value_rank(mut edit: Edit, rank: i32) -> Edit {
        if let Edit::UpdateVariable { value_rank, .. } = &mut edit {
            *value_rank = rank;
        }
        edit
    }

    fn typed(value: Value) -> ValueEdit {
        ValueEdit::Typed { value }
    }

    fn text(text: &str) -> Value {
        Value::Scalar { text: text.into() }
    }

    fn texts(items: &[&str]) -> Value {
        Value::Array {
            items: items.iter().map(|item| text(item)).collect(),
        }
    }

    #[test]
    fn sets_array_and_matrix_values() {
        let mut editor = editor();
        editor
            .apply(with_value_rank(
                update_variable(&temperature(), "Double", typed(texts(&["1.5", " 2 "]))),
                1,
            ))
            .unwrap();
        assert_eq!(
            variable(&editor, &temperature()).value.as_deref(),
            Some(
                format!(r#"<ListOfDouble xmlns="{TYPES_NS}"><Double>1.5</Double><Double>2</Double></ListOfDouble>"#)
                    .as_str()
            )
        );
        let matrix = |dimensions: Vec<u32>| {
            typed(Value::Matrix {
                items: vec![text("1"); dimensions.iter().product::<u32>() as usize],
                dimensions,
            })
        };
        editor
            .apply(with_value_rank(
                update_variable(&temperature(), "Double", matrix(vec![1, 2])),
                2,
            ))
            .unwrap();
        assert!(variable(&editor, &temperature())
            .value
            .unwrap()
            .starts_with("<Matrix"));

        let unsupported = |data_type: &str| EditError::UnsupportedValue(data_type.into());
        let cases = [
            // スカラーの ValueRank には配列を、1 次元の ValueRank には多次元配列を入れない
            (
                with_value_rank(
                    update_variable(&temperature(), "Double", typed(texts(&[]))),
                    -1,
                ),
                unsupported("Double"),
            ),
            (
                with_value_rank(
                    update_variable(&temperature(), "Double", typed(texts(&[]))),
                    2,
                ),
                unsupported("Double"),
            ),
            (
                with_value_rank(
                    update_variable(&temperature(), "Double", matrix(vec![1, 1])),
                    1,
                ),
                unsupported("Double"),
            ),
            // ValueRank と次元の数が合わない
            (
                with_value_rank(
                    update_variable(&temperature(), "Double", matrix(vec![1])),
                    2,
                ),
                unsupported("Double"),
            ),
            (
                with_value_rank(
                    update_variable(&temperature(), "i=24", typed(texts(&[]))),
                    1,
                ),
                unsupported("i=24"),
            ),
            (
                with_value_rank(
                    update_variable(&temperature(), "Double", typed(text("1"))),
                    1,
                ),
                unsupported("Double"),
            ),
            (
                with_value_rank(
                    update_variable(&temperature(), "Byte", typed(texts(&["300"]))),
                    0,
                ),
                EditError::InvalidValue(crate::xml::variant::VariantError::InvalidValue {
                    type_name: "Byte".into(),
                    value: "300".into(),
                }),
            ),
        ];
        for (edit, expected) in cases {
            assert_eq!(editor.apply(edit.clone()), Err(expected), "{edit:?}");
        }
        // 次元を問わない ValueRank には多次元配列も入れられる
        for rank in [0, -2] {
            assert!(editor
                .apply(with_value_rank(
                    update_variable(&temperature(), "Double", matrix(vec![2, 1])),
                    rank,
                ))
                .is_ok());
        }
    }

    const SETPOINT_MODEL: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:boiler</Uri><Uri>urn:di</Uri></NamespaceUris>
  <UADataType NodeId="ns=1;i=3001" BrowseName="1:Setpoint">
    <DisplayName>Setpoint</DisplayName>
    <Definition Name="1:Setpoint">
      <Field Name="Target" DataType="i=11"/>
      <Field Name="Steps" DataType="i=6" ValueRank="1"/>
      <Field Name="Mode" DataType="ns=1;i=3002" IsOptional="true"/>
    </Definition>
  </UADataType>
  <UADataType NodeId="ns=1;i=3002" BrowseName="1:Mode">
    <DisplayName>Mode</DisplayName>
    <Definition Name="1:Mode"><Field Name="Manual" Value="0"/><Field Name="Auto" Value="1"/></Definition>
  </UADataType>
  <UAVariable NodeId="ns=1;i=1" BrowseName="1:Goal" DataType="ns=1;i=3001"><DisplayName>Goal</DisplayName></UAVariable>
</UANodeSet>"#;

    fn setpoint(target: &str, mode: Option<&str>) -> ValueEdit {
        typed(Value::Structure {
            fields: vec![Some(text(target)), Some(texts(&["3"])), mode.map(text)],
        })
    }

    #[test]
    fn sets_structure_and_enum_values() {
        let mut editor = NodeSetEditor::new(crate::xml::read_nodeset(SETPOINT_MODEL).unwrap());
        let goal = NodeId::numeric(1, 1);
        editor
            .apply(update_variable(
                &goal,
                "ns=1;i=3001",
                setpoint("21.5", Some("1")),
            ))
            .unwrap();
        assert_eq!(
            variable(&editor, &goal).value.as_deref(),
            Some(
                format!(
                    r#"<ExtensionObject xmlns="{TYPES_NS}"><TypeId><Identifier>ns=1;i=3001</Identifier></TypeId><Body><Setpoint xmlns="urn:boiler"><EncodingMask>1</EncodingMask><Target>21.5</Target><Steps><Int32 xmlns="{TYPES_NS}">3</Int32></Steps><Mode>Auto_1</Mode></Setpoint></Body></ExtensionObject>"#
                )
                .as_str()
            )
        );
        editor
            .apply(update_variable(&goal, "ns=1;i=3002", typed(text("0"))))
            .unwrap();
        assert_eq!(
            variable(&editor, &goal).value.as_deref(),
            Some(format!(r#"<Int32 xmlns="{TYPES_NS}">0</Int32>"#).as_str())
        );

        let unsupported = |data_type: &str| EditError::UnsupportedValue(data_type.into());
        let cases = [
            (
                update_variable(&goal, "ns=1;i=3001", setpoint("warm", None)),
                EditError::InvalidValue(crate::xml::variant::VariantError::InvalidValue {
                    type_name: "Double".into(),
                    value: "warm".into(),
                }),
            ),
            (
                update_variable(&goal, "ns=1;i=3002", typed(text("5"))),
                EditError::InvalidValue(crate::xml::variant::VariantError::InvalidValue {
                    type_name: "Mode".into(),
                    value: "5".into(),
                }),
            ),
            (
                update_variable(&goal, "Double", setpoint("1", None)),
                unsupported("Double"),
            ),
            (
                with_value_rank(
                    update_variable(&goal, "ns=1;i=3001", setpoint("1", None)),
                    1,
                ),
                unsupported("ns=1;i=3001"),
            ),
            (
                update_variable(
                    &goal,
                    "ns=1;i=3001",
                    typed(Value::Structure {
                        fields: vec![Some(text("1"))],
                    }),
                ),
                unsupported("ns=1;i=3001"),
            ),
            // 参照用 NodeSet を読み込んでいなければ、そこにある型は分からない
            (
                update_variable(&goal, "ns=2;i=6001", typed(text("x"))),
                unsupported("ns=2;i=6001"),
            ),
        ];
        for (edit, expected) in cases {
            assert_eq!(editor.apply(edit.clone()), Err(expected), "{edit:?}");
        }
    }

    #[test]
    fn sets_values_of_types_from_reference_nodesets() {
        let mut editor = NodeSetEditor::new(crate::xml::read_nodeset(SETPOINT_MODEL).unwrap());
        let mut library = ReferenceLibrary::default();
        library.add(crate::domain::ReferenceNodeSet {
            name: "di.xml".into(),
            path: "/di.xml".into(),
            set: crate::xml::read_nodeset(
                r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:di</Uri></NamespaceUris>
  <UADataType NodeId="ns=1;i=6001" BrowseName="1:Address">
    <DisplayName>Address</DisplayName>
    <Definition Name="1:Address"><Field Name="Street" DataType="i=12"/></Definition>
  </UADataType>
</UANodeSet>"#,
            )
            .unwrap(),
        });
        let goal = NodeId::numeric(1, 1);
        let address = typed(Value::Structure {
            fields: vec![Some(text("Main"))],
        });
        editor
            .apply_with_references(update_variable(&goal, "ns=2;i=6001", address), &library)
            .unwrap();
        assert_eq!(
            variable(&editor, &goal).value.as_deref(),
            Some(
                format!(
                    r#"<ExtensionObject xmlns="{TYPES_NS}"><TypeId><Identifier>ns=2;i=6001</Identifier></TypeId><Body><Address xmlns="urn:di"><Street>Main</Street></Address></Body></ExtensionObject>"#
                )
                .as_str()
            )
        );
    }

    #[test]
    fn reads_typed_value_edits_from_the_frontend() {
        let edit: ValueEdit = serde_json::from_value(serde_json::json!({
            "kind": "typed",
            "value": { "kind": "structure", "fields": [{ "kind": "scalar", "text": "1" }, null] },
        }))
        .unwrap();
        assert_eq!(
            edit,
            typed(Value::Structure {
                fields: vec![Some(text("1")), None]
            })
        );
    }

    #[test]
    fn updates_variable_types_without_access_attributes() {
        let mut editor = editor();
        let id = editor
            .apply(add(NodeClass::VariableType, "1:SpeedType", None))
            .unwrap()
            .unwrap();
        editor
            .apply(Edit::UpdateVariable {
                node_id: id.clone(),
                data_type: "Double".into(),
                value_rank: 1,
                array_dimensions: Some(" 3 ".into()),
                access_level: Some(3),
                user_access_level: None,
                historizing: None,
                value: ValueEdit::Clear,
            })
            .unwrap();
        let UANode::VariableType(var_type) = find(&editor, &id) else {
            panic!("expected a variable type")
        };
        assert_eq!(var_type.data_type, "Double");
        assert_eq!(var_type.value_rank, 1);
        assert_eq!(var_type.array_dimensions.as_deref(), Some("3"));
    }

    #[test]
    fn rejects_invalid_variable_updates_without_changing_state() {
        let mut editor = editor();
        let scalar = |text: &str| ValueEdit::Scalar { text: text.into() };
        let with = |f: &dyn Fn(&mut Edit)| {
            let mut edit = update_variable(&temperature(), "Double", ValueEdit::Keep);
            f(&mut edit);
            edit
        };
        let cases = [
            (
                update_variable(&device(), "Double", ValueEdit::Keep),
                EditError::NotAVariable(device()),
            ),
            (
                update_variable(&NodeId::numeric(1, 9), "Double", ValueEdit::Keep),
                EditError::NodeNotFound(NodeId::numeric(1, 9)),
            ),
            (
                update_variable(&temperature(), " ", ValueEdit::Keep),
                EditError::EmptyDataType,
            ),
            (
                with(&|edit| {
                    if let Edit::UpdateVariable { value_rank, .. } = edit {
                        *value_rank = -4;
                    }
                }),
                EditError::InvalidValueRank(-4),
            ),
            (
                with(&|edit| {
                    if let Edit::UpdateVariable {
                        array_dimensions, ..
                    } = edit
                    {
                        *array_dimensions = Some("2,x".into());
                    }
                }),
                EditError::InvalidArrayDimensions("2,x".into()),
            ),
            (
                update_variable(&temperature(), "Double", scalar("hot")),
                EditError::InvalidValue(crate::xml::variant::VariantError::InvalidValue {
                    type_name: "Double".into(),
                    value: "hot".into(),
                }),
            ),
            (
                update_variable(&temperature(), "i=24", scalar("1")),
                EditError::UnsupportedValue("i=24".into()),
            ),
            (
                with(&|edit| {
                    if let Edit::UpdateVariable {
                        value_rank, value, ..
                    } = edit
                    {
                        *value_rank = 1;
                        *value = ValueEdit::Scalar { text: "1".into() };
                    }
                }),
                EditError::UnsupportedValue("Double".into()),
            ),
        ];
        for (edit, expected) in cases {
            assert_eq!(editor.apply(edit.clone()), Err(expected), "{edit:?}");
        }
        assert!(!editor.can_undo());
        assert_eq!(
            EditError::NotAVariable(device()).to_string(),
            "Node ns=1;i=1001 is not a Variable or VariableType"
        );
        assert_eq!(
            EditError::EmptyDataType.to_string(),
            "The DataType is empty"
        );
        assert_eq!(
            EditError::InvalidValueRank(-4).to_string(),
            "ValueRank -4 is not valid"
        );
        assert_eq!(
            EditError::InvalidArrayDimensions("2,x".into()).to_string(),
            "ArrayDimensions 2,x is not valid"
        );
        assert_eq!(
            EditError::UnsupportedValue("i=24".into()).to_string(),
            "This kind of value cannot be edited (DataType i=24)"
        );
    }

    #[test]
    fn deserializes_variable_updates() {
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "updateVariable",
            "nodeId": "ns=1;i=1002",
            "dataType": "Double",
            "valueRank": -1,
            "accessLevel": 3,
            "userAccessLevel": 1,
            "historizing": true,
            "value": {"kind": "scalar", "text": "1"}
        }))
        .unwrap();
        assert_eq!(
            edit,
            update_variable(
                &temperature(),
                "Double",
                ValueEdit::Scalar { text: "1".into() }
            )
        );
        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "updateVariable", "nodeId": "ns=1;i=1002", "dataType": "Double",
            "valueRank": -1, "value": {"kind": "clear"}
        }))
        .unwrap();
        assert!(matches!(
            edit,
            Edit::UpdateVariable {
                access_level: None,
                value: ValueEdit::Clear,
                ..
            }
        ));
    }

    /// Plant ─(Holds: HasComponent の派生型。library の型)→ Pump、
    /// Pump ─(Wires: HierarchicalReferences の派生型)→ Network
    fn custom_references() -> (NodeSetEditor, ReferenceLibrary) {
        let mut library = ReferenceLibrary::default();
        library.add(super::super::ReferenceNodeSet {
            name: "di.xml".into(),
            path: "/di.xml".into(),
            set: crate::xml::read_nodeset(
                r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:di</Uri></NamespaceUris>
  <UAReferenceType NodeId="ns=1;i=1" BrowseName="1:Holds">
    <DisplayName>Holds</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=47</Reference></References>
  </UAReferenceType>
  <UAReferenceType NodeId="ns=1;i=2" BrowseName="1:Wires">
    <DisplayName>Wires</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=33</Reference></References>
  </UAReferenceType>
</UANodeSet>"#,
            )
            .unwrap(),
        });
        let set = crate::xml::read_nodeset(
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:plant</Uri><Uri>urn:di</Uri></NamespaceUris>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Plant">
    <DisplayName>Plant</DisplayName>
    <References><Reference ReferenceType="ns=2;i=1">ns=1;i=2</Reference></References>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:Pump">
    <DisplayName>Pump</DisplayName>
    <References><Reference ReferenceType="ns=2;i=2">ns=1;i=3</Reference></References>
  </UAObject>
  <UAObject NodeId="ns=1;i=3" BrowseName="1:Network"><DisplayName>Network</DisplayName></UAObject>
</UANodeSet>"#,
        )
        .unwrap();
        (NodeSetEditor::new(set), library)
    }

    fn names(editor: &NodeSetEditor) -> Vec<&str> {
        let nodes = editor.set().nodes.iter();
        nodes.map(|n| n.base().browse_name.name.as_str()).collect()
    }

    #[test]
    fn duplicates_children_linked_by_reference_types_of_reference_nodesets() {
        let (mut editor, library) = custom_references();
        let edit = Edit::DuplicateNode {
            node_id: NodeId::numeric(1, 1),
        };
        editor.apply_with_references(edit, &library).unwrap();
        // つないだ相手（Network）は子ではないので複製しない
        assert_eq!(
            names(&editor),
            ["Plant", "Pump", "Network", "Plant_Copy", "Pump"]
        );
    }

    #[test]
    fn moves_nodes_linked_by_reference_types_of_reference_nodesets() {
        let (mut editor, library) = custom_references();
        let edit = Edit::MoveNodesInto {
            node_ids: vec![NodeId::numeric(1, 2)],
            parent: NodeId::numeric(1, 3),
        };
        editor.apply_with_references(edit, &library).unwrap();
        // 元の親とのつながりは外し、同じ参照型で新しい親につなぐ
        assert_eq!(find(&editor, &NodeId::numeric(1, 1)).base().references, []);
        assert_eq!(
            find(&editor, &NodeId::numeric(1, 2)).base().references,
            [
                reference("ns=2;i=2", true, NodeId::numeric(1, 3)),
                reference("ns=2;i=1", false, NodeId::numeric(1, 3)),
            ]
        );
    }

    #[test]
    fn imports_and_pastes_children_linked_by_reference_types_of_reference_nodesets() {
        let (source, library) = custom_references();
        let plant = [NodeId::numeric(1, 1)];
        let mut editor = NodeSetEditor::new(NodeSet::default());
        editor
            .import_nodes(source.set(), &library, &plant, None)
            .unwrap();
        assert_eq!(names(&editor), ["Plant", "Pump"]);

        let copied = super::super::CopiedNodes::new(source.set(), &library, &plant).unwrap();
        let mut editor = NodeSetEditor::new(NodeSet::default());
        editor.paste_nodes(&copied, &library, None).unwrap();
        assert_eq!(names(&editor), ["Plant", "Pump"]);
    }

    #[test]
    fn exports_the_children_linked_by_reference_types_of_reference_nodesets() {
        let (editor, library) = custom_references();
        let exported = crate::domain::export_nodes_with_references(
            editor.set(),
            &library,
            &[NodeId::numeric(1, 1)],
            crate::domain::ExportFormat::NodeSet,
            &[],
        )
        .unwrap();
        let subset = NodeSetEditor::new(crate::xml::read_nodeset(&exported).unwrap());
        assert_eq!(names(&subset), ["Plant", "Pump"]);
    }

    #[test]
    fn does_not_offer_members_that_custom_reference_types_already_link() {
        let mut library = ReferenceLibrary::default();
        library.add(super::super::ReferenceNodeSet {
            name: "di.xml".into(),
            path: "/di.xml".into(),
            set: crate::xml::read_nodeset(
                r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:di</Uri></NamespaceUris>
  <UAReferenceType NodeId="ns=1;i=1" BrowseName="1:Holds">
    <DisplayName>Holds</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=47</Reference></References>
  </UAReferenceType>
  <UAObjectType NodeId="ns=1;i=2" BrowseName="1:DeviceType">
    <DisplayName>DeviceType</DisplayName>
    <References>
      <Reference ReferenceType="HasSubtype" IsForward="false">i=58</Reference>
      <Reference ReferenceType="ns=1;i=1">ns=1;i=3</Reference>
    </References>
  </UAObjectType>
  <UAObject NodeId="ns=1;i=3" BrowseName="1:Lock">
    <DisplayName>Lock</DisplayName>
    <References>
      <Reference ReferenceType="HasTypeDefinition">i=58</Reference>
      <Reference ReferenceType="HasModellingRule">i=78</Reference>
    </References>
  </UAObject>
</UANodeSet>"#,
            )
            .unwrap(),
        });
        let mut editor = NodeSetEditor::new(NodeSet {
            namespace_uris: vec!["urn:plant".into(), "urn:di".into()],
            ..NodeSet::default()
        });
        let edit = Edit::Instantiate {
            type_id: NodeId::numeric(2, 2),
            browse_name: Some(QualifiedName::new(1, "Door")),
            parent: None,
        };
        let door = editor
            .apply_with_references(edit, &library)
            .unwrap()
            .unwrap();
        assert_eq!(names(&editor), ["Door", "Lock"]);
        assert_eq!(
            crate::domain::available_members(editor.set(), &library, &door),
            Some(vec![])
        );
    }
}
