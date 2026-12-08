//! Tauri IPC コマンド（入力の受け取りと Domain / XML 層の呼び出しのみを行う薄い層）

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::domain::model_design::{from_model_design, nodeset_file_name};
use crate::domain::{
    available_members, build_tree, diff_nodesets, export_node_id_csv, export_nodes_with_references,
    inherited_members, network_graph, new_nodeset, plan_csv_nodes, plan_node_id_assignment,
    reference_graph, type_details, type_hierarchy, unece_units, with_standard_aliases,
    AvailableMember, CopiedNodes, CsvRow, Edit, EditError, EditorView, EuInformation, ExportFormat,
    InheritedMember, NetworkGraph, NodeDiff, NodeId, NodeIdAssignment, NodeSet, NodeSetEditor,
    ParentLink, ReferenceGraph, ReferenceLibrary, ReferenceNodeSet, ReleaseStatus, TreeItem,
    TypeDetails, TypeTreeItem, UANode, ValidationOptions,
};
use crate::menu::{self, Language};
use crate::reference_store;
use crate::sample::{SAMPLE_FILE_NAME, SAMPLE_NODESET};
use crate::xml::model_design::read_model_design;
use crate::xml::{read_nodeset_with_report, write_nodeset};

pub mod cloud;
mod error;
use crate::domain::cloud_library::{CloudLibraryError, CloudNodeSet};
use cloud::CloudState;
pub use error::CommandError;

/// 最近使ったファイルとして覚えておく数
const MAX_RECENT_FILES: usize = 10;

/// 開いているドキュメント（エディタと保存先。新規作成して未保存なら保存先なし）
#[derive(Debug)]
struct Document {
    editor: NodeSetEditor,
    path: Option<PathBuf>,
}

/// アプリ全体で共有する状態（現在開いている NodeSet のエディタと、参照用・取り込み元に読み込んだ NodeSet）。
/// いくつかをロックするときは `document`、`references`、`import_source`、`clipboard`、`validation` の順にする
#[derive(Debug, Default)]
pub struct AppState {
    document: Mutex<Option<Document>>,
    /// 開き直しても読み込んだままにする
    references: Mutex<ReferenceLibrary>,
    /// 参照用 NodeSet のパスを覚えておくファイル（設定されていなければ覚えない）
    reference_store: OnceLock<PathBuf>,
    /// 最近開いた・保存したファイルのパスを覚えておくファイル（設定されていなければ覚えない）
    recent_store: OnceLock<PathBuf>,
    /// 検証の設定
    validation: Mutex<ValidationOptions>,
    /// 検証の設定を覚えておくファイル（設定されていなければ覚えない）
    validation_store: OnceLock<PathBuf>,
    /// ノードを取り込む元の NodeSet
    import_source: Mutex<Option<NodeSet>>,
    /// コピーしたノード（別の NodeSet を開いても残す）
    clipboard: Mutex<Option<CopiedNodes>>,
}

/// ノードを選んで取り込むための、取り込み元の NodeSet の内容
#[derive(Debug, Serialize)]
pub struct ImportSource {
    /// ファイル名
    pub name: String,
    pub nodes: Vec<UANode>,
    pub tree: Vec<TreeItem>,
}

/// ModelDesign から作った NodeSet（保存先はまだ無い）
#[derive(Debug, Serialize)]
pub struct ImportedModelDesign {
    /// 保存するときの既定のファイル名
    pub name: String,
    pub view: EditorView,
    /// 解決できなかった名前
    pub unresolved: Vec<String>,
}

/// 開いたサンプルの NodeSet（保存先はまだ無い）
#[derive(Debug, Serialize)]
pub struct SampleNodeSet {
    /// サンプルのファイル名
    pub name: String,
    pub view: EditorView,
}

/// 開いている NodeSet と別のファイルを比べた結果
#[derive(Debug, Serialize)]
pub struct NodeSetComparison {
    /// 比べたファイルの名前
    pub name: String,
    pub nodes: Vec<NodeDiff>,
}

/// 前回読み込んでいた参照用 NodeSet を読み込み直した結果
#[derive(Debug, Serialize)]
pub struct RestoreReport {
    /// 読み込み直した NodeSet のファイル名
    pub loaded: Vec<String>,
    /// 読み込めなかった（そのため忘れた）もの
    pub failed: Vec<FailedReference>,
    /// NodeSet を開いていて、読み込み直したものがあれば、それを加えたエディタの状態
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<EditorView>,
}

#[derive(Debug, Serialize)]
pub struct FailedReference {
    pub path: String,
    pub error: CommandError,
}

impl AppState {
    /// 参照用 NodeSet のパスを `file` に覚える状態
    pub fn with_reference_store(file: PathBuf) -> Self {
        let state = Self::default();
        state.set_reference_store(file);
        state
    }

    /// 参照用 NodeSet のパスを覚えておくファイルを決める（最初の 1 回だけ有効）
    pub fn set_reference_store(&self, file: PathBuf) {
        let _ = self.reference_store.set(file);
    }

    /// 検証の設定を覚えておくファイルを決め、覚えていた設定を読み込む（最初の 1 回だけ有効）
    pub fn set_validation_store(&self, file: PathBuf) {
        if let Some(options) = reference_store::read_json::<ValidationOptions>(&file) {
            *self.lock_validation() = options.normalized();
        }
        let _ = self.validation_store.set(file);
    }

    /// 検証の設定（すべての項目を決まった順に）
    pub fn validation_options(&self) -> ValidationOptions {
        self.lock_validation().normalized()
    }

    /// 検証の設定を変えて覚える。開いている NodeSet があれば、その設定で検証し直した状態を返す
    pub fn set_validation_options(&self, options: ValidationOptions) -> Option<EditorView> {
        let options = options.normalized();
        if let Some(file) = self.validation_store.get() {
            if let Err(err) = reference_store::write_json(file, &options) {
                eprintln!("Failed to remember the validation options: {err}");
            }
        }
        let document = self.lock();
        *self.lock_validation() = options;
        document
            .as_ref()
            .map(|document| self.view(&document.editor, None))
    }

    /// 最近使ったファイルを覚えておくファイルを決める（最初の 1 回だけ有効）
    pub fn set_recent_store(&self, file: PathBuf) {
        let _ = self.recent_store.set(file);
    }

    /// 最近開いた・保存したファイル（新しい順）。無くなったファイルは除く
    pub fn recent_files(&self) -> Vec<String> {
        self.recent_store
            .get()
            .map(|file| reference_store::read(file))
            .unwrap_or_default()
            .into_iter()
            .filter(|path| Path::new(path).is_file())
            .collect()
    }

    /// 最近使ったファイルを忘れる
    pub fn clear_recent_files(&self) {
        if let Some(file) = self.recent_store.get() {
            if let Err(err) = reference_store::write(file, &[]) {
                eprintln!("Failed to clear the recent files: {err}");
            }
        }
    }

    /// `path` を最近使ったファイルの先頭に加える（10 件まで）。覚えられなくても操作は続ける
    fn remember_recent(&self, path: &Path) {
        let Some(file) = self.recent_store.get() else {
            return;
        };
        let path = path.to_string_lossy().into_owned();
        let mut paths = reference_store::read(file);
        paths.retain(|known| known != &path);
        paths.insert(0, path);
        paths.truncate(MAX_RECENT_FILES);
        if let Err(err) = reference_store::write(file, &paths) {
            eprintln!("Failed to remember the recent files: {err}");
        }
    }

    /// アプリに同梱した基本 NodeSet（Opc.Ua.NodeSet2.xml）を参照用に読み込み、
    /// ファイルを読み込まなくても標準の型を使えるようにする。同梱のものは覚えない
    pub fn load_bundled_references(&self) {
        self.lock_references().add(ReferenceNodeSet {
            name: BASE_NODESET_NAME.into(),
            path: String::new(),
            set: bundled_base_nodeset().clone(),
        });
    }

    /// 覚えておいた参照用 NodeSet のうち、まだ読み込んでいないものを読み込む。
    /// NodeSet を開いていなくてよい。読み込めなかったものは忘れる
    pub fn restore_references(&self) -> RestoreReport {
        let mut report = RestoreReport {
            loaded: Vec::new(),
            failed: Vec::new(),
            view: None,
        };
        let Some(file) = self.reference_store.get() else {
            return report;
        };
        for path in reference_store::read(file) {
            if self.lock_references().contains_path(&path) {
                continue;
            }
            match read_reference(&path) {
                Ok(nodeset) => {
                    report.loaded.push(nodeset.name.clone());
                    self.lock_references().add(nodeset);
                }
                Err(error) => report.failed.push(FailedReference { path, error }),
            }
        }
        self.remember_references(&self.lock_references());
        if !report.loaded.is_empty() {
            report.view = self
                .lock()
                .as_ref()
                .map(|document| self.view(&document.editor, None));
        }
        report
    }

    /// 読み込んでいる参照用 NodeSet のパスを覚える。覚えられなくても読み込みは続ける
    fn remember_references(&self, library: &ReferenceLibrary) {
        if let Some(file) = self.reference_store.get() {
            if let Err(err) = reference_store::write(file, &library.paths()) {
                eprintln!("Failed to remember reference NodeSets: {err}");
            }
        }
    }

    /// NodeSet2.xml を開いて編集対象にする。失敗時は現在のドキュメントを維持する
    pub fn open(&self, path: String) -> Result<EditorView, CommandError> {
        let xml = read_file(&path)?;
        let (set, report) = read_nodeset_with_report(&xml)?;
        let editor = NodeSetEditor::new(set).with_dropped_content(report.dropped);
        let mut document = self.lock();
        let view = self.view(&editor, None);
        let path = PathBuf::from(path);
        self.remember_recent(&path);
        *document = Some(Document {
            editor,
            path: Some(path),
        });
        Ok(view)
    }

    /// 同梱のサンプルの NodeSet を、保存先の無い新しいドキュメントとして開く
    pub fn open_sample(&self) -> Result<SampleNodeSet, CommandError> {
        let (set, report) = read_nodeset_with_report(SAMPLE_NODESET)?;
        let editor = NodeSetEditor::new(set).with_dropped_content(report.dropped);
        let mut document = self.lock();
        let view = self.view(&editor, None);
        *document = Some(Document { editor, path: None });
        Ok(SampleNodeSet {
            name: SAMPLE_FILE_NAME.to_string(),
            view,
        })
    }

    /// ModelDesign XML から NodeSet を作り、保存先の無い新しいドキュメントとして開く。
    /// 失敗時は現在のドキュメントを維持する
    pub fn open_model_design(&self, path: String) -> Result<ImportedModelDesign, CommandError> {
        let xml = read_file(&path)?;
        let design = read_model_design(&xml)?;
        let (set, unresolved) = from_model_design(&design);
        let editor = NodeSetEditor::new(set);
        let mut document = self.lock();
        let view = self.view(&editor, None);
        *document = Some(Document { editor, path: None });
        Ok(ImportedModelDesign {
            name: nodeset_file_name(&path),
            view,
            unresolved,
        })
    }

    /// 名前空間 URI を指定して空の NodeSet を新規作成し、編集対象にする。失敗時は現在のドキュメントを維持する
    pub fn create(&self, namespace_uri: String) -> Result<EditorView, CommandError> {
        let editor = NodeSetEditor::new(new_nodeset(&namespace_uri)?);
        let mut document = self.lock();
        let view = self.view(&editor, None);
        *document = Some(Document { editor, path: None });
        Ok(view)
    }

    pub fn apply(&self, edit: Edit) -> Result<EditorView, CommandError> {
        self.with_editor(|editor| {
            let focus = editor.apply_with_references(edit, &self.lock_references())?;
            Ok(self.view(editor, focus))
        })
    }

    pub fn undo(&self) -> Result<EditorView, CommandError> {
        self.with_editor(|editor| {
            editor.undo()?;
            Ok(self.view(editor, None))
        })
    }

    pub fn redo(&self) -> Result<EditorView, CommandError> {
        self.with_editor(|editor| {
            editor.redo()?;
            Ok(self.view(editor, None))
        })
    }

    /// NodeSet2.xml を参照用に読み込む（同じ名前空間を定義する NodeSet は置き換える）。
    /// 編集の履歴には入れず、開いている NodeSet が変わっても読み込んだままにする
    pub fn load_reference(&self, path: String) -> Result<EditorView, CommandError> {
        self.with_editor(|editor| {
            let nodeset = read_reference(&path)?;
            let mut library = self.lock_references();
            library.add(nodeset);
            self.remember_references(&library);
            drop(library);
            Ok(self.view(editor, None))
        })
    }

    /// `namespace_uri` を定義する参照用 NodeSet を外す
    pub fn remove_reference(&self, namespace_uri: String) -> Result<EditorView, CommandError> {
        self.with_editor(|editor| {
            let mut library = self.lock_references();
            if !library.remove(&namespace_uri) {
                return Err(CommandError::ReferenceNotLoaded(namespace_uri));
            }
            self.remember_references(&library);
            drop(library);
            Ok(self.view(editor, None))
        })
    }

    /// NodeSet2.xml を取り込み元として読み込む（前に読み込んだものと置き換える）。NodeSet を開いていなくてよい
    pub fn open_import_source(&self, path: String) -> Result<ImportSource, CommandError> {
        let ReferenceNodeSet { name, set, .. } = read_reference(&path)?;
        let source = ImportSource {
            name,
            nodes: set.nodes.clone(),
            tree: build_tree(&set),
        };
        *self.lock_import_source() = Some(set);
        Ok(source)
    }

    /// 取り込み元の `node_ids` のノードを子孫ごと、開いている NodeSet に取り込む
    pub fn import_nodes(
        &self,
        node_ids: Vec<NodeId>,
        parent: Option<ParentLink>,
    ) -> Result<EditorView, CommandError> {
        self.with_editor(|editor| {
            let source = self.lock_import_source();
            let source = source.as_ref().ok_or(CommandError::NoImportSource)?;
            let focus = editor.import_nodes(source, &node_ids, parent)?;
            Ok(self.view(editor, focus))
        })
    }

    /// 開いている NodeSet の `node_ids` のノードを子孫ごとコピーし、コピーした最上位のノードの数を返す
    pub fn copy_nodes(&self, node_ids: Vec<NodeId>) -> Result<usize, CommandError> {
        self.with_editor(|editor| {
            let copied = CopiedNodes::new(editor.set(), &node_ids)?;
            let count = copied.count();
            *self.lock_clipboard() = Some(copied);
            Ok(count)
        })
    }

    /// コピーしたノードを `parent` の下（無ければ最上位）に貼り付ける
    pub fn paste_nodes(&self, parent: Option<NodeId>) -> Result<EditorView, CommandError> {
        self.with_editor(|editor| {
            let clipboard = self.lock_clipboard();
            let copied = clipboard.as_ref().ok_or(CommandError::NothingCopied)?;
            let focus = editor.paste_nodes(copied, parent.as_ref())?;
            Ok(self.view(editor, focus))
        })
    }

    /// `node_ids` のノードとその子孫（空ならすべて）の一覧を、表として `path` に書き出す
    pub fn export_nodes(
        &self,
        node_ids: Vec<NodeId>,
        format: ExportFormat,
        excluded: Vec<ReleaseStatus>,
        path: String,
    ) -> Result<(), CommandError> {
        self.with_editor(|editor| {
            let table = export_nodes_with_references(
                editor.set(),
                &self.lock_references(),
                &node_ids,
                format,
                &excluded,
            )
            .map_err(CommandError::NodeNotFound)?;
            write_atomically(Path::new(&path), &table)
                .map_err(|source| CommandError::Write { path, source })
        })
    }

    /// 開いている NodeSet と `path` の NodeSet2.xml のノードの違い
    pub fn compare_nodeset(&self, path: String) -> Result<NodeSetComparison, CommandError> {
        self.with_editor(|editor| {
            let ReferenceNodeSet { name, set, .. } = read_reference(&path)?;
            Ok(NodeSetComparison {
                name,
                nodes: diff_nodesets(editor.set(), &set),
            })
        })
    }

    /// CSV の各行から作るノードと、作れない理由（NodeSet は変えない）
    pub fn preview_csv_nodes(&self, path: String) -> Result<Vec<CsvRow>, CommandError> {
        self.with_editor(|editor| {
            let csv = read_file(&path)?;
            plan_csv_nodes(editor.set(), &csv).map_err(|err| EditError::from(err).into())
        })
    }

    /// CSV の問題の無い行のノードを作る
    pub fn add_csv_nodes(&self, path: String) -> Result<EditorView, CommandError> {
        self.with_editor(|editor| {
            let csv = read_file(&path)?;
            let focus = editor.add_csv_nodes(&csv)?;
            Ok(self.view(editor, focus))
        })
    }

    /// UA-ModelCompiler 形式の NodeId 一覧 CSV を `path` に書き出す
    pub fn export_node_id_csv(&self, path: String) -> Result<(), CommandError> {
        self.with_editor(|editor| {
            write_atomically(Path::new(&path), export_node_id_csv(editor.set()))
                .map_err(|source| CommandError::Write { path, source })
        })
    }

    /// `path` の NodeId 一覧 CSV に合わせた NodeId の割り当て（NodeSet は変えない）
    pub fn preview_node_id_assignment(
        &self,
        path: String,
    ) -> Result<NodeIdAssignment, CommandError> {
        self.with_editor(|editor| Ok(plan_node_id_assignment(editor.set(), &read_file(&path)?)))
    }

    /// `path` の NodeId 一覧 CSV に合わせて NodeId を変える
    pub fn assign_node_ids(&self, path: String) -> Result<EditorView, CommandError> {
        self.with_editor(|editor| {
            let csv = read_file(&path)?;
            editor.assign_node_ids(&csv)?;
            Ok(self.view(editor, None))
        })
    }

    /// 参照用 NodeSet を加えたエディタの状態（`document` をロックしたまま呼んでよい）
    fn view(&self, editor: &NodeSetEditor, focus: Option<NodeId>) -> EditorView {
        let mut view = EditorView::with_references(editor, focus, &self.lock_references());
        let issues = std::mem::take(&mut view.overview.issues);
        view.overview.issues = self.lock_validation().apply(issues);
        view
    }

    /// 開いているファイルへ上書き保存する
    pub fn save(&self) -> Result<EditorView, CommandError> {
        self.with_document(|document| {
            let path = document.path.clone().ok_or(CommandError::NotSavedYet)?;
            self.write(document, path)
        })
    }

    /// 指定したパスへ保存し、以後の保存先をそのパスにする
    pub fn save_as(&self, path: String) -> Result<EditorView, CommandError> {
        self.with_document(|document| self.write(document, PathBuf::from(path)))
    }

    /// 書き込みに成功したときだけ保存先と保存済み状態を更新する。
    /// 標準の名前で書いた参照型・DataType の Alias を補い、他のツールでも読めるファイルにする
    fn write(&self, document: &mut Document, path: PathBuf) -> Result<EditorView, CommandError> {
        let xml = write_nodeset(&with_standard_aliases(document.editor.set()));
        write_atomically(&path, &xml).map_err(|err| CommandError::Write {
            path: path.to_string_lossy().into_owned(),
            source: err,
        })?;
        if document.path.as_ref() != Some(&path) {
            self.remember_recent(&path);
        }
        document.path = Some(path);
        document.editor.mark_saved();
        Ok(self.view(&document.editor, None))
    }

    /// 指定ノードを中心とした参照関係グラフ
    pub fn reference_graph(&self, node_id: NodeId) -> Result<ReferenceGraph, CommandError> {
        self.with_editor(|editor| {
            let external = self.lock_references().view(editor.set()).nodes;
            reference_graph(editor.set(), &node_id, &external)
                .ok_or(CommandError::NodeNotFound(node_id))
        })
    }

    /// 開いている NodeSet と参照用 NodeSet をまとめた、ネットワーク図のデータ
    pub fn network_graph(&self) -> Result<NetworkGraph, CommandError> {
        self.with_editor(|editor| Ok(network_graph(editor.set(), &self.lock_references())))
    }

    /// 型が上位の型・Interface から継承した子ノード
    pub fn inherited_members(&self, type_id: NodeId) -> Result<Vec<InheritedMember>, CommandError> {
        self.with_editor(|editor| {
            inherited_members(editor.set(), &self.lock_references(), &type_id)
                .ok_or(CommandError::NodeNotFound(type_id))
        })
    }

    /// Object・Variable に追加できる、型のインスタンス宣言（Optional・Placeholder など）
    pub fn available_members(&self, node_id: NodeId) -> Result<Vec<AvailableMember>, CommandError> {
        self.with_editor(|editor| {
            available_members(editor.set(), &self.lock_references(), &node_id)
                .ok_or(CommandError::NodeNotFound(node_id))
        })
    }

    /// NodeSet の型と、その上位の型の継承関係
    /// 型の継承関係の木。`include_references` なら参照用 NodeSet の型もすべて入れる
    pub fn type_hierarchy(
        &self,
        include_references: bool,
    ) -> Result<Vec<TypeTreeItem>, CommandError> {
        self.with_editor(|editor| {
            Ok(type_hierarchy(
                editor.set(),
                &self.lock_references(),
                include_references,
            ))
        })
    }

    /// 型（参照用 NodeSet の型を含む）の内容。閲覧用で、編集はしない
    pub fn type_details(&self, type_id: NodeId) -> Result<TypeDetails, CommandError> {
        self.with_editor(|editor| {
            type_details(editor.set(), &self.lock_references(), &type_id)
                .ok_or(CommandError::NodeNotFound(type_id))
        })
    }

    /// 開いているドキュメントに保存していない変更があるか（何も開いていなければ false）
    pub fn has_unsaved_changes(&self) -> bool {
        self.lock()
            .as_ref()
            .is_some_and(|document| document.editor.is_dirty())
    }

    /// 編集中にパニックしても状態自体は一貫しているため、ポイズンは無視して使い続ける
    fn lock(&self) -> MutexGuard<'_, Option<Document>> {
        self.document.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_validation(&self) -> MutexGuard<'_, ValidationOptions> {
        self.validation
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_references(&self) -> MutexGuard<'_, ReferenceLibrary> {
        self.references
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_import_source(&self) -> MutexGuard<'_, Option<NodeSet>> {
        self.import_source
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_clipboard(&self) -> MutexGuard<'_, Option<CopiedNodes>> {
        self.clipboard
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn with_document<T>(
        &self,
        f: impl FnOnce(&mut Document) -> Result<T, CommandError>,
    ) -> Result<T, CommandError> {
        let mut guard = self.lock();
        let document = guard.as_mut().ok_or(CommandError::NoDocument)?;
        f(document)
    }

    fn with_editor<T>(
        &self,
        f: impl FnOnce(&mut NodeSetEditor) -> Result<T, CommandError>,
    ) -> Result<T, CommandError> {
        self.with_document(|document| f(&mut document.editor))
    }
}

/// NodeSet2.xml を参照用に読み込む（名前はファイル名）
const BASE_NODESET_NAME: &str = "Opc.Ua.NodeSet2.xml";

/// 同梱した基本 NodeSet（OPC Foundation の Opc.Ua.NodeSet2.xml）。読むのは最初の 1 回だけ
fn bundled_base_nodeset() -> &'static NodeSet {
    static BASE: OnceLock<NodeSet> = OnceLock::new();
    BASE.get_or_init(|| {
        read_nodeset_with_report(include_str!("../../resources/Opc.Ua.NodeSet2.xml"))
            .expect("the bundled base NodeSet is a valid NodeSet2.xml")
            .0
    })
}

fn read_reference(path: &str) -> Result<ReferenceNodeSet, CommandError> {
    let set: NodeSet = read_nodeset_with_report(&read_file(path)?)?.0;
    let name = Path::new(path).file_name().map_or_else(
        || path.to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    Ok(ReferenceNodeSet {
        name,
        path: path.to_string(),
        set,
    })
}

fn read_file(path: &str) -> Result<String, CommandError> {
    std::fs::read_to_string(path).map_err(|err| CommandError::Io {
        path: path.to_string(),
        source: err,
    })
}

/// 同じディレクトリの一時ファイルへ書いてから置き換え、途中で失敗しても既存のファイルを壊さない。
/// 一時ファイルは保存ごとに新しく作るので、同じ出力先への保存が重なっても互いの一時ファイルに触れない
fn write_atomically(path: &Path, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
    let (temp, mut file) = create_temp_file(path)?;
    let result = (|| {
        file.write_all(contents.as_ref())?;
        file.sync_all()?;
        if let Ok(metadata) = std::fs::metadata(path) {
            std::fs::set_permissions(&temp, metadata.permissions())?;
        }
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// `path` と同じディレクトリに、まだ無い名前（プロセス ID と通し番号付き）の一時ファイルを作る
fn create_temp_file(path: &Path) -> std::io::Result<(PathBuf, std::fs::File)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    loop {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = path.with_file_name(format!(
            ".{file_name}.{}-{number}.nodeweaver-tmp",
            std::process::id()
        ));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
        {
            Ok(file) => return Ok((temp, file)),
            // 前に終了したプロセスが残した同じ名前のファイルには触れず、次の番号にする
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(err),
        }
    }
}

#[tauri::command]
pub fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// NodeSet2.xml を開き、ノード一覧・ツリー・バリデーション結果を返す
#[tauri::command(async)]
pub fn open_nodeset(state: State<'_, AppState>, path: String) -> Result<EditorView, CommandError> {
    state.open(path)
}

/// 名前空間 URI を指定して空の NodeSet を新規作成する
#[tauri::command]
pub fn create_nodeset(
    state: State<'_, AppState>,
    namespace_uri: String,
) -> Result<EditorView, CommandError> {
    state.create(namespace_uri)
}

/// ModelDesign XML から NodeSet を作って開く
#[tauri::command]
pub fn open_model_design(
    state: State<'_, AppState>,
    path: String,
) -> Result<ImportedModelDesign, CommandError> {
    state.open_model_design(path)
}

/// 同梱のサンプルの NodeSet を開く
#[tauri::command]
pub fn open_sample_nodeset(state: State<'_, AppState>) -> Result<SampleNodeSet, CommandError> {
    state.open_sample()
}

#[tauri::command]
pub fn apply_edit(state: State<'_, AppState>, edit: Edit) -> Result<EditorView, CommandError> {
    state.apply(edit)
}

#[tauri::command]
pub fn undo(state: State<'_, AppState>) -> Result<EditorView, CommandError> {
    state.undo()
}

#[tauri::command]
pub fn redo(state: State<'_, AppState>) -> Result<EditorView, CommandError> {
    state.redo()
}

#[tauri::command(async)]
pub fn save_nodeset(state: State<'_, AppState>) -> Result<EditorView, CommandError> {
    state.save()
}

#[tauri::command(async)]
pub fn save_nodeset_as(
    state: State<'_, AppState>,
    path: String,
) -> Result<EditorView, CommandError> {
    state.save_as(path)
}

/// メニューの表示言語を切り替える
#[tauri::command]
pub fn set_menu_language(app: AppHandle, language: Language) -> Result<(), CommandError> {
    menu::apply(&app, language).map_err(|err| CommandError::Menu(err.to_string()))
}

/// メニューの項目のうち、今使えるもの（操作の名前 → 使えるか）を反映する
/// 最近使ったファイル（新しい順）。macOS の「最近使ったファイルを開く」も同じ一覧にする
#[tauri::command]
pub fn get_recent_files(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<String>, CommandError> {
    let paths = state.recent_files();
    menu::set_recent_files(&app, paths.clone())
        .map_err(|err| CommandError::Menu(err.to_string()))?;
    Ok(paths)
}

/// 最近使ったファイルを忘れる
#[tauri::command]
pub fn clear_recent_files(app: AppHandle, state: State<'_, AppState>) -> Result<(), CommandError> {
    state.clear_recent_files();
    menu::set_recent_files(&app, Vec::new()).map_err(|err| CommandError::Menu(err.to_string()))
}

#[tauri::command]
pub fn set_menu_state(
    app: AppHandle,
    enabled: std::collections::HashMap<String, bool>,
) -> Result<(), CommandError> {
    menu::set_enabled(&app, &enabled).map_err(|err| CommandError::Menu(err.to_string()))
}

/// 前回読み込んでいた参照用 NodeSet を読み込み直す
#[tauri::command(async)]
pub fn restore_reference_nodesets(state: State<'_, AppState>) -> RestoreReport {
    state.restore_references()
}

/// NodeSet2.xml を参照用に読み込む
#[tauri::command(async)]
pub fn load_reference_nodeset(
    state: State<'_, AppState>,
    path: String,
) -> Result<EditorView, CommandError> {
    state.load_reference(path)
}

#[tauri::command]
pub fn remove_reference_nodeset(
    state: State<'_, AppState>,
    namespace_uri: String,
) -> Result<EditorView, CommandError> {
    state.remove_reference(namespace_uri)
}

#[tauri::command]
pub fn get_reference_graph(
    state: State<'_, AppState>,
    node_id: NodeId,
) -> Result<ReferenceGraph, CommandError> {
    state.reference_graph(node_id)
}

#[tauri::command(async)]
pub fn get_network_graph(state: State<'_, AppState>) -> Result<NetworkGraph, CommandError> {
    state.network_graph()
}

/// ネットワーク図のウィンドウを開く（すでに開いていれば前に出す）
#[tauri::command(async)]
pub fn open_network_window(app: AppHandle, title: String) -> Result<(), CommandError> {
    crate::network_window::open(&app, &title).map_err(|err| CommandError::Window(err.to_string()))
}

#[tauri::command]
pub fn get_inherited_members(
    state: State<'_, AppState>,
    node_id: NodeId,
) -> Result<Vec<InheritedMember>, CommandError> {
    state.inherited_members(node_id)
}

#[tauri::command]
pub fn get_available_members(
    state: State<'_, AppState>,
    node_id: NodeId,
) -> Result<Vec<AvailableMember>, CommandError> {
    state.available_members(node_id)
}

/// EngineeringUnits に選べる単位（UNECE）
pub fn units() -> Vec<EuInformation> {
    unece_units()
}

/// UA Cloud Library の API キーを設定してあるか
#[tauri::command]
pub fn has_cloud_api_key(cloud: State<'_, CloudState>) -> Result<bool, CommandError> {
    cloud.has_api_key()
}

/// UA Cloud Library の API キーをキーチェーンに覚える（空なら忘れる）
#[tauri::command]
pub fn set_cloud_api_key(cloud: State<'_, CloudState>, key: String) -> Result<(), CommandError> {
    cloud.set_api_key(&key)
}

/// UA Cloud Library で NodeSet を探す
#[tauri::command]
pub async fn search_cloud_library(
    app: AppHandle,
    query: String,
    offset: u32,
) -> Result<Vec<CloudNodeSet>, CommandError> {
    in_background(app, move |cloud| cloud.search(&query, offset)).await
}

/// UA Cloud Library から NodeSet をダウンロードし、置いたファイルのパスを返す
#[tauri::command]
pub async fn download_cloud_nodeset(
    app: AppHandle,
    identifier: i64,
) -> Result<String, CommandError> {
    in_background(app, move |cloud| cloud.download(identifier)).await
}

/// 通信を、画面を止めないよう別のスレッドで行う
async fn in_background<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&CloudState) -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    tauri::async_runtime::spawn_blocking(move || work(&app.state::<CloudState>()))
        .await
        .map_err(|err| CloudLibraryError::Connection(err.to_string()))?
}

#[tauri::command]
pub fn get_validation_options(state: State<'_, AppState>) -> ValidationOptions {
    state.validation_options()
}

/// 検証の設定を変える。開いている NodeSet があれば、検証し直した状態を返す
#[tauri::command]
pub fn set_validation_options(
    state: State<'_, AppState>,
    options: ValidationOptions,
) -> Option<EditorView> {
    state.set_validation_options(options)
}

#[tauri::command]
pub fn get_units() -> Vec<EuInformation> {
    units()
}

#[tauri::command]
pub fn get_type_hierarchy(
    state: State<'_, AppState>,
    include_references: bool,
) -> Result<Vec<TypeTreeItem>, CommandError> {
    state.type_hierarchy(include_references)
}

#[tauri::command]
pub fn get_type_details(
    state: State<'_, AppState>,
    node_id: NodeId,
) -> Result<TypeDetails, CommandError> {
    state.type_details(node_id)
}

/// NodeSet2.xml をノードの取り込み元として読み込む
#[tauri::command(async)]
pub fn open_import_source(
    state: State<'_, AppState>,
    path: String,
) -> Result<ImportSource, CommandError> {
    state.open_import_source(path)
}

#[tauri::command]
pub fn import_nodes(
    state: State<'_, AppState>,
    node_ids: Vec<NodeId>,
    parent: Option<ParentLink>,
) -> Result<EditorView, CommandError> {
    state.import_nodes(node_ids, parent)
}

/// ノードを子孫ごとコピーする
#[tauri::command]
pub fn copy_nodes(
    state: State<'_, AppState>,
    node_ids: Vec<NodeId>,
) -> Result<usize, CommandError> {
    state.copy_nodes(node_ids)
}

/// コピーしたノードを貼り付ける
#[tauri::command]
pub fn paste_nodes(
    state: State<'_, AppState>,
    parent: Option<NodeId>,
) -> Result<EditorView, CommandError> {
    state.paste_nodes(parent)
}

/// ノードの一覧を CSV・Markdown の表、または NodeSet2.xml として書き出す
/// （ReleaseStatus が `excluded` のノードは書かない）
#[tauri::command]
pub fn export_nodes_table(
    state: State<'_, AppState>,
    node_ids: Vec<NodeId>,
    format: ExportFormat,
    excluded: Vec<ReleaseStatus>,
    path: String,
) -> Result<(), CommandError> {
    state.export_nodes(node_ids, format, excluded, path)
}

/// 開いている NodeSet と別の NodeSet2.xml を比べる
#[tauri::command(async)]
pub fn compare_nodeset(
    state: State<'_, AppState>,
    path: String,
) -> Result<NodeSetComparison, CommandError> {
    state.compare_nodeset(path)
}

/// CSV の各行から作るノードと、作れない理由
#[tauri::command(async)]
pub fn preview_csv_nodes(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<CsvRow>, CommandError> {
    state.preview_csv_nodes(path)
}

/// CSV の問題の無い行のノードを作る
#[tauri::command]
pub fn add_csv_nodes(state: State<'_, AppState>, path: String) -> Result<EditorView, CommandError> {
    state.add_csv_nodes(path)
}

/// 画面で作った画像（ネットワーク図の PNG）を `path` に保存する
#[tauri::command(async)]
pub fn save_image(path: String, data: Vec<u8>) -> Result<(), CommandError> {
    write_atomically(Path::new(&path), data).map_err(|source| CommandError::Write { path, source })
}

/// UA-ModelCompiler 形式の NodeId 一覧 CSV を書き出す
#[tauri::command(async)]
pub fn export_node_id_csv_file(
    state: State<'_, AppState>,
    path: String,
) -> Result<(), CommandError> {
    state.export_node_id_csv(path)
}

/// NodeId 一覧 CSV に合わせた NodeId の割り当て
#[tauri::command(async)]
pub fn preview_node_id_assignment(
    state: State<'_, AppState>,
    path: String,
) -> Result<NodeIdAssignment, CommandError> {
    state.preview_node_id_assignment(path)
}

/// NodeId 一覧 CSV に合わせて NodeId を変える
#[tauri::command]
pub fn assign_node_ids(
    state: State<'_, AppState>,
    path: String,
) -> Result<EditorView, CommandError> {
    state.assign_node_ids(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::DiffKind;
    use crate::domain::{RuleSetting, Severity, ValidationRule};
    use crate::xml::XmlError;
    use std::path::PathBuf;

    fn fixture(name: &str) -> String {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn test_get_app_version() {
        let version = get_app_version();
        assert_eq!(version, "0.6.0");
    }

    fn opened() -> AppState {
        let state = AppState::default();
        state.open(fixture("minimal_nodeset2.xml")).unwrap();
        state
    }

    fn add_object(name: &str) -> Edit {
        serde_json::from_value(serde_json::json!({
            "type": "addNode", "nodeClass": "Object", "browseName": name
        }))
        .unwrap()
    }

    #[test]
    fn open_returns_view_of_file() {
        let state = AppState::default();
        let view = state.open(fixture("minimal_nodeset2.xml")).unwrap();
        assert_eq!(view.overview.nodes.len(), 2);
        assert_eq!(view.overview.tree.len(), 1);
        assert!(view.overview.issues.is_empty());
        assert!(!view.can_undo && !view.can_redo);
        assert_eq!(view.focus_node_id, None);
    }

    #[test]
    fn open_reports_missing_file() {
        let path = fixture("does_not_exist.xml");
        let err = AppState::default().open(path.clone()).unwrap_err();
        assert!(matches!(err, CommandError::Io { .. }));
        assert!(
            err.to_string()
                .starts_with(&format!("Failed to read {path}: ")),
            "{err}"
        );
    }

    #[test]
    fn open_reports_invalid_xml_as_message() {
        let path =
            std::env::temp_dir().join(format!("nodeweaver-invalid-{}.xml", std::process::id()));
        std::fs::write(&path, "<NotANodeSet/>").unwrap();
        let err = AppState::default()
            .open(path.to_string_lossy().into_owned())
            .unwrap_err();
        std::fs::remove_file(&path).unwrap();

        assert!(matches!(
            err,
            CommandError::Xml(XmlError::UnexpectedRoot(_))
        ));
        assert_eq!(
            serde_json::to_value(&err).unwrap(),
            serde_json::json!({
                "code": "unexpectedRoot",
                "element": "NotANodeSet",
                "message": "Root element must be UANodeSet, found NotANodeSet",
            })
        );
    }

    #[test]
    fn editing_requires_an_open_document() {
        let state = AppState::default();
        for result in [state.apply(add_object("1:A")), state.undo(), state.redo()] {
            let err = result.unwrap_err();
            assert!(matches!(err, CommandError::NoDocument));
            assert_eq!(err.to_string(), "No NodeSet is open");
        }
    }

    #[test]
    fn apply_undo_redo_update_the_open_document() {
        let state = opened();
        let view = state.apply(add_object("1:Motor")).unwrap();
        assert_eq!(view.overview.nodes.len(), 3);
        assert_eq!(view.focus_node_id.unwrap().to_string(), "ns=1;i=1003");
        assert!(view.can_undo);

        let view = state.undo().unwrap();
        assert_eq!(view.overview.nodes.len(), 2);
        assert!(view.can_redo);
        assert_eq!(view.focus_node_id, None);

        let view = state.redo().unwrap();
        assert_eq!(view.overview.nodes.len(), 3);
        assert!(!view.can_redo);
    }

    #[test]
    fn reports_unsaved_changes_of_the_open_document() {
        assert!(
            !AppState::default().has_unsaved_changes(),
            "nothing is open, so nothing can be lost"
        );

        let state = opened();
        assert!(!state.has_unsaved_changes());
        state.apply(add_object("1:Motor")).unwrap();
        assert!(state.has_unsaved_changes());
        state.undo().unwrap();
        assert!(
            !state.has_unsaved_changes(),
            "undoing back to the saved state is clean"
        );
    }

    #[test]
    fn menu_errors_are_reported_as_messages() {
        let err = CommandError::Menu("main thread is gone".into());
        assert_eq!(
            serde_json::to_value(&err).unwrap()["message"],
            "Failed to update the menu: main thread is gone"
        );
    }

    #[test]
    fn edit_errors_are_reported_as_messages() {
        let state = opened();
        let err = state.redo().unwrap_err();
        assert!(matches!(err, CommandError::Edit(EditError::NothingToRedo)));
        assert_eq!(serde_json::to_value(&err).unwrap()["code"], "nothingToRedo");
    }

    #[test]
    fn failed_open_keeps_the_current_document() {
        let state = opened();
        state.apply(add_object("1:Motor")).unwrap();
        assert!(state.open(fixture("does_not_exist.xml")).is_err());
        let view = state.undo().unwrap();
        assert_eq!(view.overview.nodes.len(), 2);
    }

    #[test]
    fn reopening_resets_history() {
        let state = opened();
        state.apply(add_object("1:Motor")).unwrap();
        let view = state.open(fixture("minimal_nodeset2.xml")).unwrap();
        assert!(!view.can_undo);
        assert!(matches!(
            state.undo(),
            Err(CommandError::Edit(EditError::NothingToUndo))
        ));
    }

    const DI: &str = "http://opcfoundation.org/UA/DI/";

    /// DI の型を 1 つだけ持つ参照用 NodeSet を一時ファイルに書く
    fn write_di_nodeset(dir: &std::path::Path) -> String {
        let path = dir.join("Opc.Ua.Di.NodeSet2.xml");
        std::fs::write(
            &path,
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>http://opcfoundation.org/UA/DI/</Uri></NamespaceUris>
  <Models><Model ModelUri="http://opcfoundation.org/UA/DI/" Version="1.04.0"/></Models>
  <UAObjectType NodeId="ns=1;i=1002" BrowseName="1:DeviceType"><DisplayName>DeviceType</DisplayName></UAObjectType>
</UANodeSet>"#,
        )
        .unwrap();
        path.to_string_lossy().into_owned()
    }

    fn add_di_namespace() -> Edit {
        serde_json::from_value(serde_json::json!({
            "type": "updateModelInfo",
            "namespaceUris": ["http://example.com/NodeWeaver/Sample", DI],
            "models": []
        }))
        .unwrap()
    }

    #[test]
    fn the_bundled_base_nodeset_offers_the_standard_types() {
        let dir = scratch_dir("bundled");
        let store = dir.join("references.json");
        let state = AppState::with_reference_store(store.clone());
        state.load_bundled_references();
        let view = state.open_sample().unwrap().view;
        let issues = view.overview.issues.len();
        let summary = &view.references.nodesets[0];
        assert_eq!(summary.name, "Opc.Ua.NodeSet2.xml");
        assert_eq!(summary.namespace_uri, "http://opcfoundation.org/UA/");
        assert!(summary.bundled && summary.available);
        let has = |id: u32| {
            let id = NodeId::numeric(0, id);
            view.references.nodes.iter().any(|n| n.node_id() == &id)
        };
        // BaseEventType・AlarmConditionType・FiniteStateMachineType・NamespaceMetadataType
        assert!(has(2041) && has(2915) && has(2771) && has(11616));
        assert_eq!(
            AppState::default()
                .open_sample()
                .unwrap()
                .view
                .overview
                .issues
                .len(),
            issues,
            "the sample is valid against the base NodeSet too"
        );

        // 標準の型（AlarmConditionType）のインスタンスを、Mandatory な子ごと作れる
        let view = state
            .apply(Edit::Instantiate {
                type_id: NodeId::numeric(0, 2915),
                browse_name: Some(crate::domain::QualifiedName::new(1, "Overheat")),
                parent: None,
            })
            .unwrap();
        let alarm = view.focus_node_id.clone().unwrap();
        let children: Vec<String> = view
            .overview
            .nodes
            .iter()
            .filter(|n| {
                serde_json::to_value(n).unwrap()["parentNodeId"] == alarm.to_string().as_str()
            })
            .map(|n| n.base().browse_name.name.clone())
            .collect();
        for name in [
            "EventId",
            "Severity",
            "EnabledState",
            "ActiveState",
            "InputNode",
        ] {
            assert!(children.iter().any(|c| c == name), "{name} in {children:?}");
        }
        assert_eq!(view.overview.issues.len(), issues);

        // 同梱の NodeSet は覚えない（次の起動でも同梱のものを読む）
        state.remember_references(&state.lock_references());
        assert_eq!(reference_store::read(&store), Vec::<String>::new());
    }

    #[test]
    fn an_alarm_inside_a_type_is_valid_and_is_instantiated_with_the_type() {
        let state = AppState::with_reference_store(scratch_dir("alarm-in-type").join("r.json"));
        state.load_bundled_references();
        let issues = state.open_sample().unwrap().view.overview.issues.len();
        let apply = |edit: serde_json::Value| {
            let view = state.apply(serde_json::from_value(edit).unwrap()).unwrap();
            let focus = view.focus_node_id.clone().unwrap().to_string();
            (view, focus)
        };
        let (_, device_type) = apply(serde_json::json!({
            "type": "addTopLevelNode", "nodeClass": "ObjectType", "browseName": "1:DeviceType"
        }));
        // 型の中に NonExclusiveLimitAlarmType のインスタンス宣言を置く
        let (_, alarm) = apply(serde_json::json!({
            "type": "instantiate", "typeId": "i=9906", "browseName": "1:Overheat",
            "parent": { "nodeId": device_type, "referenceType": "HasComponent" }
        }));
        let (view, _) = apply(serde_json::json!({
            "type": "setModellingRule", "nodeId": alarm, "rule": "Mandatory"
        }));
        assert_eq!(
            view.overview.issues.len(),
            issues,
            "{:?}",
            view.overview.issues
        );

        // 型のインスタンスにも、アラームが必須の子ごと作られる
        let before = view.overview.nodes.len();
        let (view, _) = apply(serde_json::json!({
            "type": "instantiate", "typeId": device_type, "browseName": "1:Device1"
        }));
        assert_eq!(
            view.overview.issues.len(),
            issues,
            "{:?}",
            view.overview.issues
        );
        // Device1 と、アラーム（型の中の宣言と同じ数のノード）
        let declared = view
            .overview
            .nodes
            .iter()
            .skip_while(|n| n.node_id().to_string() != alarm)
            .take_while(|n| n.base().browse_name.name != "Device1")
            .count();
        assert_eq!(view.overview.nodes.len(), before + 1 + declared);
    }

    #[test]
    fn reference_nodesets_add_their_types_to_every_view() {
        let dir = scratch_dir("references");
        let path = write_di_nodeset(&dir);
        let state = opened();

        let view = state.load_reference(path.clone()).unwrap();
        let summary = &view.references.nodesets[0];
        assert_eq!(summary.name, "Opc.Ua.Di.NodeSet2.xml");
        assert_eq!(summary.namespace_uri, DI);
        assert!(
            !summary.available,
            "the open NodeSet has no DI namespace yet"
        );
        assert!(view.references.nodes.is_empty());
        assert!(!view.can_undo, "loading a reference is not an edit");

        let view = state.apply(add_di_namespace()).unwrap();
        assert!(view.references.nodesets[0].available);
        let ids: Vec<String> = view
            .references
            .nodes
            .iter()
            .map(|node| node.node_id().to_string())
            .collect();
        assert_eq!(ids, ["ns=2;i=1002"]);
        assert!(state.undo().unwrap().references.nodes.is_empty());
        assert_eq!(state.redo().unwrap().references.nodes.len(), 1);

        let view = state.open(fixture("minimal_nodeset2.xml")).unwrap();
        assert_eq!(
            view.references.nodesets.len(),
            1,
            "references stay loaded for the next NodeSet"
        );

        let view = state.remove_reference(DI.into()).unwrap();
        assert!(view.references.nodesets.is_empty());
        let err = state.remove_reference(DI.into()).unwrap_err();
        assert!(matches!(&err, CommandError::ReferenceNotLoaded(uri) if uri == DI));
        assert_eq!(
            err.to_string(),
            "No reference NodeSet defines http://opcfoundation.org/UA/DI/"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn instantiates_types_of_reference_nodesets() {
        let dir = scratch_dir("instantiate-reference");
        let state = opened();
        state.load_reference(write_di_nodeset(&dir)).unwrap();
        state.apply(add_di_namespace()).unwrap();

        let view = state
            .apply(Edit::Instantiate {
                type_id: "ns=2;i=1002".parse().unwrap(),
                browse_name: Some(crate::domain::QualifiedName::parse("1:Device1").unwrap()),
                parent: None,
            })
            .unwrap();
        let focus = view.focus_node_id.unwrap();
        let instance = view
            .overview
            .nodes
            .iter()
            .find(|node| node.node_id() == &focus)
            .unwrap();
        assert!(instance.base().references.iter().any(|r| {
            r.reference_type == "HasTypeDefinition" && r.target.to_string() == "ns=2;i=1002"
        }));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reference_nodesets_are_remembered_for_the_next_start() {
        let dir = scratch_dir("remember-references");
        let store = dir.join("config").join("reference-nodesets.json");
        let path = write_di_nodeset(&dir);
        let state = AppState::with_reference_store(store.clone());
        state.open(fixture("minimal_nodeset2.xml")).unwrap();
        state.load_reference(path.clone()).unwrap();

        // 次の起動では、NodeSet を開く前に読み込み直す
        let next = AppState::with_reference_store(store.clone());
        let report = next.restore_references();
        assert_eq!(report.loaded, vec!["Opc.Ua.Di.NodeSet2.xml"]);
        assert!(report.failed.is_empty());
        assert!(report.view.is_none(), "no NodeSet is open yet");
        let view = next.open(fixture("minimal_nodeset2.xml")).unwrap();
        assert_eq!(view.references.nodesets[0].namespace_uri, DI);
        // 読み込み済みのものは読み込み直さない
        let again = next.restore_references();
        assert!(again.loaded.is_empty() && again.view.is_none());

        // 読み込み直す前に NodeSet を開いていれば、参照用 NodeSet を加えた表示も返す
        let opened_first = AppState::with_reference_store(store.clone());
        opened_first.open(fixture("minimal_nodeset2.xml")).unwrap();
        let report = opened_first.restore_references();
        assert_eq!(report.view.unwrap().references.nodesets.len(), 1);

        next.remove_reference(DI.into()).unwrap();
        let after_removal = AppState::with_reference_store(store);
        assert!(after_removal.restore_references().loaded.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn opened_and_saved_files_are_remembered_newest_first() {
        let dir = scratch_dir("recent-files");
        let store = dir.join("config").join("recent-files.json");
        let first = copy_fixture_to(&dir);
        let second = dir.join("second.xml").to_string_lossy().into_owned();
        std::fs::copy(&first, &second).unwrap();

        let state = AppState::default();
        state.set_recent_store(store.clone());
        assert!(state.recent_files().is_empty());
        state.open(first.clone()).unwrap();
        state.open(second.clone()).unwrap();
        // 開き直したファイルは先頭に移す（重複させない）
        state.open(first.clone()).unwrap();
        assert_eq!(state.recent_files(), vec![first.clone(), second.clone()]);
        // 開けなかったファイルは覚えない
        assert!(state.open(fixture("does_not_exist.xml")).is_err());
        // 別名で保存した先も覚える
        let saved = dir.join("saved.xml").to_string_lossy().into_owned();
        state.save_as(saved.clone()).unwrap();
        assert_eq!(
            state.recent_files(),
            vec![saved.clone(), first.clone(), second.clone()]
        );

        // 次の起動でも覚えている。無くなったファイルは一覧に出さない
        std::fs::remove_file(&second).unwrap();
        let next = AppState::default();
        next.set_recent_store(store.clone());
        assert_eq!(next.recent_files(), vec![saved, first]);

        next.clear_recent_files();
        assert!(next.recent_files().is_empty());
        let after_clear = AppState::default();
        after_clear.set_recent_store(store);
        assert!(after_clear.recent_files().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn remembers_at_most_ten_recent_files() {
        let dir = scratch_dir("recent-limit");
        let state = AppState::default();
        state.set_recent_store(dir.join("recent-files.json"));
        let source = copy_fixture_to(&dir);
        let paths: Vec<String> = (0..12)
            .map(|i| {
                let path = dir.join(format!("m{i}.xml")).to_string_lossy().into_owned();
                std::fs::copy(&source, &path).unwrap();
                state.open(path.clone()).unwrap();
                path
            })
            .collect();
        let expected: Vec<String> = paths.iter().rev().take(10).cloned().collect();
        assert_eq!(state.recent_files(), expected);
        // 覚えておくファイルが無ければ何も覚えない
        let forgetful = AppState::default();
        forgetful.open(source).unwrap();
        assert!(forgetful.recent_files().is_empty());
        forgetful.clear_recent_files();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn restoring_drops_files_that_cannot_be_read() {
        let dir = scratch_dir("restore-failure");
        let store = dir.join("reference-nodesets.json");
        let path = write_di_nodeset(&dir);
        let gone = dir.join("gone.xml").to_string_lossy().into_owned();
        crate::reference_store::write(&store, &[gone.clone(), path.clone()]).unwrap();

        let report = AppState::with_reference_store(store.clone()).restore_references();
        assert_eq!(report.loaded, vec!["Opc.Ua.Di.NodeSet2.xml"]);
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["failed"][0]["path"], gone.as_str());
        assert_eq!(json["failed"][0]["error"]["code"], "readFailed");
        assert_eq!(json["failed"].as_array().unwrap().len(), 1);
        // 読み込めなかったものは忘れる
        assert_eq!(crate::reference_store::read(&store), vec![path]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn without_a_store_nothing_is_remembered() {
        let dir = scratch_dir("no-store");
        let state = opened();
        state.load_reference(write_di_nodeset(&dir)).unwrap();
        let report = AppState::default().restore_references();
        assert!(report.loaded.is_empty() && report.failed.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn validation_uses_the_reference_nodesets() {
        let dir = scratch_dir("reference-validation");
        let state = opened();
        state.apply(add_di_namespace()).unwrap();
        let view = state
            .apply(
                serde_json::from_value(serde_json::json!({
                    "type": "addReference", "nodeId": "ns=1;i=1001",
                    "referenceType": "Organizes", "isForward": true, "target": "ns=2;i=7777"
                }))
                .unwrap(),
            )
            .unwrap();
        assert!(view.overview.issues.is_empty(), "DI is not loaded yet");

        let unresolved = |view: &EditorView| {
            view.overview
                .issues
                .iter()
                .any(|issue| issue.message.contains("ns=2;i=7777"))
        };
        assert!(unresolved(
            &state.load_reference(write_di_nodeset(&dir)).unwrap()
        ));
        assert!(!unresolved(&state.undo().unwrap()));
        assert!(unresolved(&state.redo().unwrap()));
        assert!(!unresolved(&state.remove_reference(DI.into()).unwrap()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn graph_labels_nodes_of_reference_nodesets() {
        let dir = scratch_dir("reference-graph");
        let state = opened();
        state.load_reference(write_di_nodeset(&dir)).unwrap();
        state.apply(add_di_namespace()).unwrap();
        state
            .apply(
                serde_json::from_value(serde_json::json!({
                    "type": "addReference", "nodeId": "ns=1;i=1001",
                    "referenceType": "HasInterface", "isForward": true, "target": "ns=2;i=1002"
                }))
                .unwrap(),
            )
            .unwrap();

        let graph = state.reference_graph(NodeId::numeric(1, 1001)).unwrap();
        let node = graph
            .nodes
            .iter()
            .find(|node| node.node_id == NodeId::numeric(2, 1002))
            .unwrap();
        assert_eq!(node.label, "DeviceType");
        assert_eq!(
            node.node_class, None,
            "it is still outside the open NodeSet"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn imports_nodes_from_another_nodeset() {
        let state = opened();
        assert!(matches!(
            state.import_nodes(vec![NodeId::numeric(1, 5001)], None),
            Err(CommandError::NoImportSource)
        ));
        let source = state
            .open_import_source(fixture("rich_nodeset2.xml"))
            .unwrap();
        assert_eq!(source.name, "rich_nodeset2.xml");
        assert!(!source.nodes.is_empty());
        assert!(!source.tree.is_empty());

        let view = state
            .import_nodes(vec![NodeId::numeric(1, 5001)], None)
            .unwrap();
        // Pump1 は取り込み先の名前空間で、空いている数値を割り当てる
        assert_eq!(view.focus_node_id, Some(NodeId::numeric(1, 1003)));
        assert!(view.can_undo);
        assert!(view
            .overview
            .nodes
            .iter()
            .any(|n| n.base().browse_name.to_string() == "1:Pump1"));
        assert!(matches!(
            state.import_nodes(vec![], None),
            Err(CommandError::Edit(EditError::EmptySelection))
        ));
    }

    #[test]
    fn copies_and_pastes_nodes_between_nodesets() {
        let state = AppState::default();
        assert!(matches!(
            state.copy_nodes(vec![NodeId::numeric(1, 5001)]),
            Err(CommandError::NoDocument)
        ));
        state.open(fixture("rich_nodeset2.xml")).unwrap();
        assert!(matches!(
            state.paste_nodes(None),
            Err(CommandError::NothingCopied)
        ));
        assert!(matches!(
            state.copy_nodes(vec![]),
            Err(CommandError::Edit(EditError::EmptySelection))
        ));
        assert_eq!(state.copy_nodes(vec![NodeId::numeric(1, 5001)]).unwrap(), 1);

        // 別の NodeSet を開いても、コピーしたノードを貼り付けられる
        state.open(fixture("minimal_nodeset2.xml")).unwrap();
        let view = state.paste_nodes(None).unwrap();
        assert_eq!(view.focus_node_id, Some(NodeId::numeric(1, 1003)));
        assert!(view.can_undo);
        assert!(view
            .overview
            .nodes
            .iter()
            .any(|n| n.base().browse_name.to_string() == "1:Pump1"));
        let again = state.paste_nodes(Some(NodeId::numeric(0, 85))).unwrap();
        assert_ne!(again.focus_node_id, view.focus_node_id);
    }

    #[test]
    fn opens_a_model_design_as_an_unsaved_nodeset() {
        let state = opened();
        let opened = state
            .open_model_design(fixture("Boiler.ModelDesign.xml"))
            .unwrap();
        assert_eq!(opened.name, "Boiler.NodeSet2.xml");
        assert!(opened.unresolved.is_empty(), "{:?}", opened.unresolved);
        assert!(!opened.view.dirty && !opened.view.can_undo);
        let overview = &opened.view.overview;
        assert!(overview.issues.is_empty(), "{:?}", overview.issues);
        assert_eq!(overview.namespace_uris, ["http://example.com/Boiler/"]);
        let names: Vec<String> = overview
            .nodes
            .iter()
            .map(|n| n.base().browse_name.name.clone())
            .collect();
        for name in [
            "BoilerMode",
            "BoilerType",
            "Temperature",
            "Start",
            "Boiler1",
        ] {
            assert!(names.contains(&name.to_string()), "{name} in {names:?}");
        }
        // 保存先は無い（別名で保存する）
        assert!(state.save().is_err());

        // 解決できない名前も返す。ModelDesign でないファイルは開かず、今のドキュメントを残す
        let path =
            std::env::temp_dir().join(format!("nodeweaver-design-{}.xml", std::process::id()));
        std::fs::write(
            &path,
            r#"<ModelDesign TargetNamespace="urn:x"><Object SymbolicName="A" TypeDefinition="ua:Nope" xmlns:ua="http://opcfoundation.org/UA/"/></ModelDesign>"#,
        )
        .unwrap();
        let opened = state
            .open_model_design(path.to_string_lossy().into_owned())
            .unwrap();
        assert_eq!(
            opened.name,
            "nodeweaver-design-{}.NodeSet2.xml".replace("{}", &std::process::id().to_string())
        );
        assert_eq!(opened.unresolved, ["ua:Nope"]);
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(
            state.open_model_design(fixture("minimal_nodeset2.xml")),
            Err(CommandError::Xml(XmlError::NotModelDesign(_)))
        ));
        assert!(state.open_model_design(fixture("missing.xml")).is_err());
        let current = state.undo().unwrap_err();
        assert!(matches!(current, CommandError::Edit(_)), "{current:?}");
        assert!(state.type_hierarchy(false).is_ok());
    }

    #[test]
    fn opens_the_sample_nodeset_as_an_unsaved_document() {
        let state = opened();
        let sample = state.open_sample().unwrap();
        assert_eq!(sample.name, "BoilerPlant.NodeSet2.xml");
        let overview = &sample.view.overview;
        assert!(overview.issues.is_empty(), "{:?}", overview.issues);
        assert!(!sample.view.dirty && !sample.view.can_undo);
        let names: Vec<String> = overview
            .nodes
            .iter()
            .map(|n| n.base().browse_name.name.clone())
            .collect();
        for name in [
            "BoilerMode",
            "BurnerSettings",
            "BoilerType",
            "Plant",
            "Boiler1",
            "Start",
        ] {
            assert!(names.iter().any(|n| n == name), "{name} is missing");
        }
        assert!(sample.view.dropped_content.is_empty());
        // 値はどれも編集できる形で読める（列挙型・構造体・配列を含む。
        // EnumStrings と Method の引数はそれぞれ専用のフォームで編集する）
        for (node, value) in overview.nodes.iter().zip(&overview.values) {
            let base = node.base();
            if let UANode::Variable(variable) = node {
                let own_form =
                    ["EnumStrings", "InputArguments"].contains(&base.browse_name.name.as_str());
                if variable.value.is_some() && !own_form {
                    assert!(value.is_some(), "{} cannot be edited", base.browse_name);
                }
            }
        }
        let burner = overview
            .nodes
            .iter()
            .position(|n| n.node_id() == &NodeId::numeric(1, 5006))
            .unwrap();
        assert!(matches!(
            overview.values[burner],
            Some(crate::domain::ValueView::Typed { value: Some(_), .. })
        ));
        // 保存先が無いので、上書き保存では保存先を尋ねる
        assert!(matches!(state.save(), Err(CommandError::NotSavedYet)));
    }

    #[test]
    fn importing_needs_a_readable_nodeset_and_an_open_document() {
        let state = AppState::default();
        assert!(matches!(
            state.open_import_source(fixture("does_not_exist.xml")),
            Err(CommandError::Io { .. })
        ));
        state
            .open_import_source(fixture("rich_nodeset2.xml"))
            .unwrap();
        assert!(matches!(
            state.import_nodes(vec![NodeId::numeric(1, 5001)], None),
            Err(CommandError::NoDocument)
        ));
    }

    #[test]
    fn exports_nodes_as_a_table() {
        let dir = scratch_dir("export");
        let path = dir.join("nodes.csv");
        let path_text = path.to_string_lossy().into_owned();
        assert!(matches!(
            AppState::default().export_nodes(vec![], ExportFormat::Csv, vec![], path_text.clone()),
            Err(CommandError::NoDocument)
        ));

        let state = opened();
        state
            .export_nodes(vec![], ExportFormat::Csv, vec![], path_text.clone())
            .unwrap();
        let csv = std::fs::read_to_string(&path).unwrap();
        assert!(csv.starts_with("NodeClass,NodeId,"));
        assert_eq!(csv.lines().count(), 3, "header and two nodes");
        state
            .export_nodes(
                vec![],
                ExportFormat::Csv,
                vec![ReleaseStatus::Released],
                path_text.clone(),
            )
            .unwrap();
        let csv = std::fs::read_to_string(&path).unwrap();
        assert_eq!(csv.lines().count(), 1, "only the header");

        state
            .export_nodes(
                vec![NodeId::numeric(1, 1002)],
                ExportFormat::Markdown,
                vec![],
                path_text.clone(),
            )
            .unwrap();
        let markdown = std::fs::read_to_string(&path).unwrap();
        assert_eq!(markdown.lines().count(), 3, "header, rule and one node");

        state
            .export_nodes(
                vec![NodeId::numeric(1, 1002)],
                ExportFormat::NodeSet,
                vec![],
                path_text.clone(),
            )
            .unwrap();
        let subset = crate::xml::read_nodeset(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(subset.find_node(&NodeId::numeric(1, 1002)).is_some());

        assert!(matches!(
            state.export_nodes(
                vec![NodeId::numeric(1, 9)],
                ExportFormat::Csv,
                vec![],
                path_text
            ),
            Err(CommandError::NodeNotFound(_))
        ));
        let missing_dir = dir.join("missing").join("nodes.csv");
        assert!(matches!(
            state.export_nodes(
                vec![],
                ExportFormat::Csv,
                vec![],
                missing_dir.to_string_lossy().into_owned()
            ),
            Err(CommandError::Write { .. })
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn exports_a_type_dictionary_that_names_the_types_of_the_reference_nodesets() {
        let dir = scratch_dir("binary-schema");
        let model = dir.join("model.xml");
        std::fs::write(
            &model,
            r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>urn:vendor:pump</Uri></NamespaceUris>
  <UADataType NodeId="ns=1;i=1" BrowseName="1:Limits">
    <DisplayName>Limits</DisplayName>
    <References><Reference ReferenceType="HasSubtype" IsForward="false">i=22</Reference></References>
    <Definition Name="1:Limits">
      <Field Name="Range" DataType="i=884"/>
      <Field Name="Since" DataType="i=294"/>
    </Definition>
  </UADataType>
</UANodeSet>"#,
        )
        .unwrap();
        let state = AppState::with_reference_store(dir.join("r.json"));
        state.load_bundled_references();
        state.open(model.to_string_lossy().into_owned()).unwrap();
        let path = dir.join("model.Types.bsd");
        state
            .export_nodes(
                vec![],
                ExportFormat::BinarySchema,
                vec![],
                path.to_string_lossy().into_owned(),
            )
            .unwrap();
        let bsd = std::fs::read_to_string(&path).unwrap();
        // 基本 NodeSet の構造体は名前で、UtcTime は上位の組み込み型で書く
        assert!(
            bsd.contains(r#"<opc:Field Name="Range" TypeName="ua:Range"/>"#),
            "{bsd}"
        );
        assert!(
            bsd.contains(r#"<opc:Field Name="Since" TypeName="opc:DateTime"/>"#),
            "{bsd}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_network_graph_joins_the_nodeset_with_the_reference_nodesets() {
        assert!(matches!(
            AppState::default().network_graph(),
            Err(CommandError::NoDocument)
        ));
        let state = AppState::with_reference_store(scratch_dir("network").join("r.json"));
        state.load_bundled_references();
        state.open(fixture("minimal_nodeset2.xml")).unwrap();
        let graph = state.network_graph().unwrap();
        // 基本 NodeSet の Root フォルダから始まり、開いた NodeSet のノードもつながる
        assert_eq!(graph.roots, ["http://opcfoundation.org/UA/::i=84"]);
        let device = graph
            .nodes
            .iter()
            .find(|node| node.node_id == Some(NodeId::numeric(1, 1001)))
            .unwrap();
        assert!(device.own);
        assert!(graph
            .edges
            .iter()
            .any(|edge| edge.target == device.id && edge.hierarchical));
        assert!(graph.nodes.len() > 1000);
    }

    #[test]
    fn saves_an_image_made_by_the_frontend() {
        let dir = scratch_dir("image");
        let path = dir.join("network.png");
        // PNG の先頭 8 バイト（テキストとしては正しくない UTF-8）
        let png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        save_image(path.to_string_lossy().into_owned(), png.clone()).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), png);
        assert!(matches!(
            save_image(
                dir.join("missing")
                    .join("a.png")
                    .to_string_lossy()
                    .into_owned(),
                png
            ),
            Err(CommandError::Write { .. })
        ));
    }

    #[test]
    fn saves_through_a_temp_file_of_its_own() {
        let dir = scratch_dir("temp-files");
        let path = dir.join("Model.xml");
        // 同じ出力先へ別の保存が書いている途中の一時ファイル（以前の固定の名前）
        let other = dir.join(".Model.xml.nodeweaver-tmp");
        std::fs::write(&other, "another save").unwrap();
        write_atomically(&path, "mine").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine");
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "another save");
        // 書き込めなければ自分の一時ファイルだけを消す
        std::fs::create_dir(dir.join("Folder.xml")).unwrap();
        assert!(write_atomically(&dir.join("Folder.xml"), "x").is_err());
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [".Model.xml.nodeweaver-tmp", "Folder.xml", "Model.xml"]
        );
    }

    #[test]
    fn saves_to_the_same_path_at_the_same_time() {
        let dir = scratch_dir("same-path");
        let path = dir.join("network.png");
        let writers: Vec<_> = (0..8)
            .map(|writer| {
                let path = path.clone();
                std::thread::spawn(move || {
                    (0..25)
                        .map(|round| write_atomically(&path, format!("{writer}-{round}")))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for writer in writers {
            for result in writer.join().unwrap() {
                result.unwrap();
            }
        }
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.ends_with("-24"), "{written}");
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["network.png"], "no temp files are left");
    }

    #[test]
    fn exports_and_assigns_model_compiler_node_ids() {
        let dir = scratch_dir("node-ids");
        let path = dir.join("Sample.NodeIds.csv");
        let path_text = path.to_string_lossy().into_owned();
        assert!(matches!(
            AppState::default().export_node_id_csv(path_text.clone()),
            Err(CommandError::NoDocument)
        ));

        let state = opened();
        state.export_node_id_csv(path_text.clone()).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "SampleDevice,1001,Object\r\nSampleDevice_Temperature,1002,Variable\r\n"
        );
        assert!(matches!(
            state.export_node_id_csv(
                dir.join("missing")
                    .join("a.csv")
                    .to_string_lossy()
                    .into_owned()
            ),
            Err(CommandError::Write { .. })
        ));

        std::fs::write(
            &path,
            "SampleDevice_Temperature,7,Variable\nGone,8,Object\n",
        )
        .unwrap();
        let plan = state.preview_node_id_assignment(path_text.clone()).unwrap();
        assert_eq!(plan.assigned.len(), 1);
        assert_eq!(plan.unmatched, ["Gone"]);

        let view = state.assign_node_ids(path_text.clone()).unwrap();
        assert_eq!(view.focus_node_id, None);
        assert!(view
            .overview
            .nodes
            .iter()
            .any(|n| n.node_id() == &NodeId::numeric(1, 7)));
        assert!(matches!(
            state.assign_node_ids(path_text.clone()),
            Err(CommandError::Edit(EditError::NoNodeIdsToAssign))
        ));
        assert!(matches!(
            state
                .preview_node_id_assignment(dir.join("missing.csv").to_string_lossy().into_owned()),
            Err(CommandError::Io { .. })
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn previews_and_adds_nodes_from_csv() {
        let dir = scratch_dir("csv-nodes");
        let path = dir.join("nodes.csv");
        let path_text = path.to_string_lossy().into_owned();
        std::fs::write(
            &path,
            "NodeClass,BrowseName,Parent\nVariable,1:Pressure,ns=1;i=1001\nMethod,1:Lonely,\n",
        )
        .unwrap();
        assert!(matches!(
            AppState::default().preview_csv_nodes(path_text.clone()),
            Err(CommandError::NoDocument)
        ));

        let state = opened();
        let rows = state.preview_csv_nodes(path_text.clone()).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].node_id, Some(NodeId::numeric(1, 1003)));
        assert!(!rows[1].problems.is_empty());

        let view = state.add_csv_nodes(path_text.clone()).unwrap();
        assert_eq!(view.focus_node_id, Some(NodeId::numeric(1, 1003)));
        assert_eq!(view.overview.nodes.len(), 3);

        std::fs::write(&path, "NodeClass\nObject\n").unwrap();
        assert!(matches!(
            state.preview_csv_nodes(path_text.clone()),
            Err(CommandError::Edit(EditError::Csv(_)))
        ));
        assert!(matches!(
            state.add_csv_nodes(dir.join("missing.csv").to_string_lossy().into_owned()),
            Err(CommandError::Io { .. })
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn compares_the_open_nodeset_with_another_file() {
        let fixture_path = fixture("minimal_nodeset2.xml");
        assert!(matches!(
            AppState::default().compare_nodeset(fixture_path.clone()),
            Err(CommandError::NoDocument)
        ));

        let state = opened();
        let same = state.compare_nodeset(fixture_path.clone()).unwrap();
        assert_eq!(same.name, "minimal_nodeset2.xml");
        assert!(same.nodes.is_empty());

        state.apply(add_object("1:Extra")).unwrap();
        let changed = state.compare_nodeset(fixture_path).unwrap();
        assert_eq!(changed.nodes.len(), 1);
        assert_eq!(changed.nodes[0].kind, DiffKind::Added);
        assert_eq!(changed.nodes[0].browse_name, "1:Extra");

        let dir = scratch_dir("compare");
        assert!(matches!(
            state.compare_nodeset(dir.join("missing.xml").to_string_lossy().into_owned()),
            Err(CommandError::Io { .. })
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn loading_references_needs_a_readable_nodeset_and_an_open_document() {
        let dir = scratch_dir("reference-errors");
        let path = write_di_nodeset(&dir);
        assert!(matches!(
            AppState::default().load_reference(path),
            Err(CommandError::NoDocument)
        ));
        assert!(matches!(
            AppState::default().remove_reference(DI.into()),
            Err(CommandError::NoDocument)
        ));

        let state = opened();
        assert!(matches!(
            state.load_reference(fixture("does_not_exist.xml")),
            Err(CommandError::Io { .. })
        ));
        let invalid = dir.join("invalid.xml");
        std::fs::write(&invalid, "<NotANodeSet/>").unwrap();
        assert!(matches!(
            state.load_reference(invalid.to_string_lossy().into_owned()),
            Err(CommandError::Xml(_))
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// テストごとに独立した一時ディレクトリ
    #[test]
    fn validation_options_filter_issues_and_are_remembered() {
        let dir = scratch_dir("validation-options");
        let store = dir.join("config").join("validation-options.json");
        let state = AppState::default();
        state.set_validation_store(store.clone());
        assert_eq!(state.validation_options(), ValidationOptions::default());
        // 開いていなければ、設定を覚えるだけ
        let off = ValidationOptions {
            rules: vec![RuleSetting {
                rule: ValidationRule::DuplicateNodeId,
                enabled: false,
                severity: Severity::Error,
            }],
        };
        assert!(state.set_validation_options(off).is_none());

        let path = copy_fixture_to(&dir);
        let mut xml = std::fs::read_to_string(&path).unwrap();
        let duplicate = xml[xml.find("<UAVariable").unwrap()..xml.find("</UAVariable>").unwrap()]
            .to_string()
            + "</UAVariable>";
        xml = xml.replace("</UANodeSet>", &format!("{duplicate}</UANodeSet>"));
        std::fs::write(&path, xml).unwrap();
        let view = state.open(path).unwrap();
        assert!(view.overview.issues.is_empty(), "the rule is off");

        let warn = ValidationOptions {
            rules: vec![RuleSetting {
                rule: ValidationRule::DuplicateNodeId,
                enabled: true,
                severity: Severity::Warning,
            }],
        };
        let view = state.set_validation_options(warn).unwrap();
        assert_eq!(view.overview.issues.len(), 1);
        assert_eq!(view.overview.issues[0].severity, Severity::Warning);

        // 次の起動でも同じ設定を使う（すべての項目を並べて覚える）
        let restarted = AppState::default();
        restarted.set_validation_store(store);
        let remembered = restarted.validation_options();
        assert_eq!(remembered.rules.len(), ValidationRule::ALL.len());
        assert_eq!(
            remembered.setting(ValidationRule::DuplicateNodeId).severity,
            Severity::Warning
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn scratch_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("nodeweaver-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn copy_fixture_to(dir: &std::path::Path) -> String {
        let path = dir.join("model.xml");
        std::fs::copy(fixture("minimal_nodeset2.xml"), &path).unwrap();
        path.to_string_lossy().into_owned()
    }

    fn node_count_in(path: &str) -> usize {
        crate::xml::read_nodeset(&std::fs::read_to_string(path).unwrap())
            .unwrap()
            .nodes
            .len()
    }

    #[test]
    fn save_writes_edits_back_to_the_opened_file() {
        let dir = scratch_dir("save");
        let path = copy_fixture_to(&dir);
        let state = AppState::default();
        assert!(!state.open(path.clone()).unwrap().dirty);

        assert!(state.apply(add_object("1:Motor")).unwrap().dirty);
        let view = state.save().unwrap();
        assert!(!view.dirty);
        assert!(view.can_undo, "saving keeps the undo history");
        assert_eq!(node_count_in(&path), 3);

        let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
        assert_eq!(leftovers.len(), 1, "no temporary file is left behind");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn save_defines_the_aliases_of_the_standard_names_it_writes() {
        // フィクスチャには Alias が無く、参照型・DataType を標準の名前で書いている
        let dir = scratch_dir("aliases");
        let path = copy_fixture_to(&dir);
        let state = AppState::default();
        state.open(path.clone()).unwrap();
        state.apply(add_object("1:Motor")).unwrap();
        state.save().unwrap();

        let saved = crate::xml::read_nodeset(&std::fs::read_to_string(&path).unwrap()).unwrap();
        for name in ["Organizes", "HasTypeDefinition", "HasComponent", "Double"] {
            assert!(
                saved.aliases.iter().any(|a| a.alias == name),
                "{name} has an alias"
            );
        }
        for node in &saved.nodes {
            for reference in &node.base().references {
                assert!(saved.resolve_node_id(&reference.reference_type).is_ok());
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn save_as_changes_where_later_saves_go() {
        let dir = scratch_dir("save-as");
        let original = copy_fixture_to(&dir);
        let copy = dir.join("copy.xml").to_string_lossy().into_owned();
        let state = AppState::default();
        state.open(original.clone()).unwrap();

        state.apply(add_object("1:Motor")).unwrap();
        assert!(!state.save_as(copy.clone()).unwrap().dirty);
        state.apply(add_object("1:Pump")).unwrap();
        state.save().unwrap();

        assert_eq!(node_count_in(&original), 2, "the original is untouched");
        assert_eq!(node_count_in(&copy), 4);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn creates_a_new_nodeset_without_a_file() {
        let state = opened();
        state.apply(add_object("1:Motor")).unwrap();

        let view = state.create("urn:example:boiler".into()).unwrap();
        assert!(view.overview.nodes.is_empty());
        assert_eq!(view.overview.namespace_uris, ["urn:example:boiler"]);
        assert!(!view.dirty);
        assert!(!view.can_undo, "the new document has its own history");

        let view = state.apply(add_object("1:Boiler")).unwrap();
        assert!(view.dirty);
        let err = state.save().unwrap_err();
        assert!(matches!(err, CommandError::NotSavedYet));
        assert_eq!(
            err.to_string(),
            "This NodeSet has not been saved yet. Choose where to save it"
        );
    }

    #[test]
    fn a_new_nodeset_is_saved_with_save_as() {
        let dir = scratch_dir("new");
        let path = dir.join("boiler.xml").to_string_lossy().into_owned();
        let state = AppState::default();
        state.create("urn:example:boiler".into()).unwrap();
        state.apply(add_object("1:Boiler")).unwrap();

        assert!(!state.save_as(path.clone()).unwrap().dirty);
        assert_eq!(node_count_in(&path), 1);
        state.apply(add_object("1:Burner")).unwrap();
        state.save().unwrap();
        assert_eq!(node_count_in(&path), 2, "later saves go to the chosen file");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn failed_creation_keeps_the_current_document() {
        let state = opened();
        state.apply(add_object("1:Motor")).unwrap();
        let err = state.create("  ".into()).unwrap_err();
        assert_eq!(err.to_string(), "The namespace URI is empty");
        assert_eq!(state.undo().unwrap().overview.nodes.len(), 2);
    }

    #[test]
    fn saving_requires_an_open_document() {
        let state = AppState::default();
        for result in [state.save(), state.save_as("/tmp/unused.xml".into())] {
            assert!(matches!(result, Err(CommandError::NoDocument)));
        }
    }

    #[test]
    fn failed_save_keeps_the_document_and_its_path() {
        let dir = scratch_dir("save-fail");
        let path = copy_fixture_to(&dir);
        let state = AppState::default();
        state.open(path.clone()).unwrap();
        state.apply(add_object("1:Motor")).unwrap();

        let missing = dir
            .join("no-such-dir/out.xml")
            .to_string_lossy()
            .into_owned();
        let err = state.save_as(missing.clone()).unwrap_err();
        assert!(matches!(err, CommandError::Write { .. }));
        assert!(
            err.to_string()
                .starts_with(&format!("Failed to write {missing}: ")),
            "{err}"
        );

        let view = state.save().unwrap();
        assert!(!view.dirty);
        assert_eq!(
            node_count_in(&path),
            3,
            "later saves still go to the opened file"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn open_reports_content_that_cannot_be_kept_until_saved() {
        let dir = scratch_dir("dropped");
        let path = dir.join("model.xml");
        let xml = std::fs::read_to_string(fixture("minimal_nodeset2.xml"))
            .unwrap()
            .replace(
                "</UANodeSet>",
                "<Extensions><Vendor/></Extensions><Aliases><Note/></Aliases></UANodeSet>",
            );
        std::fs::write(&path, xml).unwrap();
        let path_string = path.to_string_lossy().into_owned();

        let state = AppState::default();
        let view = state.open(path_string).unwrap();
        // Extensions は XML のまま保持され、Aliases 内の未知の要素のみ失われる
        assert_eq!(view.dropped_content, vec!["Note".to_string()]);
        assert!(!view.dirty);

        let view = state.save().unwrap();
        assert!(view.dropped_content.is_empty());
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(
            saved.contains("<Extensions><Vendor/></Extensions>"),
            "{saved}"
        );
        assert!(!saved.contains("<Note"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn lists_the_units_to_choose_from() {
        let units = units();
        assert!(units.iter().any(|unit| unit.display_name.text == "°C"));
    }

    #[test]
    fn inherited_members_and_type_hierarchy_of_open_document() {
        let state = AppState::default();
        assert!(matches!(
            state.inherited_members(NodeId::numeric(1, 1001)),
            Err(CommandError::NoDocument)
        ));
        assert!(matches!(
            state.type_hierarchy(false),
            Err(CommandError::NoDocument)
        ));

        state.open_sample().unwrap();
        // 参照用 NodeSet が無いので、BaseObjectType から継承したものは分からない
        assert_eq!(
            state.inherited_members(NodeId::numeric(1, 1001)).unwrap(),
            []
        );
        assert!(matches!(
            state.inherited_members(NodeId::numeric(1, 1)),
            Err(CommandError::NodeNotFound(_))
        ));
        let roots: Vec<String> = state
            .type_hierarchy(false)
            .unwrap()
            .into_iter()
            .map(|item| item.label)
            .collect();
        assert_eq!(roots, ["BaseObjectType", "Enumeration", "Structure"]);

        // 同梱の基本 NodeSet の型は、求めたときだけ木に入り、内容を閲覧できる
        assert!(matches!(
            state.type_details(NodeId::numeric(0, 2041)),
            Err(CommandError::NodeNotFound(_))
        ));
        state.load_bundled_references();
        fn count(items: &[TypeTreeItem]) -> usize {
            items.iter().map(|item| 1 + count(&item.children)).sum()
        }
        let local = count(&state.type_hierarchy(false).unwrap());
        assert!(count(&state.type_hierarchy(true).unwrap()) > local + 500);
        let event = state.type_details(NodeId::numeric(0, 2041)).unwrap();
        assert_eq!(event.label, "BaseEventType");
        assert!(!event.local);
        assert!(event
            .members
            .iter()
            .any(|member| member.browse_name.name == "Severity"));
        assert_eq!(
            state
                .type_details(NodeId::numeric(1, 1001))
                .unwrap()
                .supertype,
            Some(NodeId::numeric(0, 58))
        );
    }

    #[test]
    fn lists_and_adds_the_optional_members_of_the_type_of_an_instance() {
        let state = AppState::default();
        let boiler = NodeId::numeric(1, 5002);
        assert!(matches!(
            state.available_members(boiler.clone()),
            Err(CommandError::NoDocument)
        ));

        state.open_sample().unwrap();
        // サンプルの Boiler1 は Optional な子も持っている
        assert_eq!(state.available_members(boiler).unwrap(), []);
        let view = state
            .apply(Edit::Instantiate {
                type_id: NodeId::numeric(1, 1001),
                browse_name: Some(crate::domain::QualifiedName::new(1, "Boiler2")),
                parent: None,
            })
            .unwrap();
        let boiler = view.focus_node_id.unwrap();
        let members = state.available_members(boiler.clone()).unwrap();
        let names: Vec<String> = members.iter().map(|m| m.browse_name.to_string()).collect();
        assert_eq!(names, ["1:Burner"]);
        assert!(matches!(
            state.available_members(NodeId::numeric(1, 1)),
            Err(CommandError::NodeNotFound(_))
        ));

        let edit: Edit = serde_json::from_value(serde_json::json!({
            "type": "addTypeMembers",
            "nodeId": boiler.to_string(),
            "members": [{ "declaration": names[0] }],
        }))
        .unwrap();
        let view = state.apply(edit).unwrap();
        assert!(view.can_undo);
        assert_eq!(state.available_members(boiler).unwrap(), []);
    }

    #[test]
    fn reference_graph_of_open_document() {
        let state = AppState::default();
        assert!(matches!(
            state.reference_graph(NodeId::numeric(1, 1001)),
            Err(CommandError::NoDocument)
        ));

        state.open(fixture("minimal_nodeset2.xml")).unwrap();
        let graph = state.reference_graph(NodeId::numeric(1, 1001)).unwrap();
        assert_eq!(graph.nodes[0].label, "SampleDevice");
        assert_eq!(graph.edges.len(), 3);

        let missing = NodeId::numeric(1, 9);
        let err = state.reference_graph(missing).unwrap_err();
        assert!(matches!(err, CommandError::NodeNotFound(_)));
        assert_eq!(err.to_string(), "Node ns=1;i=9 was not found");
    }
}
