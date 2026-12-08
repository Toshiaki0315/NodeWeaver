import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ask, open, save } from '@tauri-apps/plugin-dialog';
import type { ConfirmDialog, Language } from '../i18n/messages';
import type {
  CloudNodeSet,
  CsvRow,
  Edit,
  EditorView,
  ExportFormat,
  ImportSource,
  NodeSetComparison,
  ParentLink,
  ReferenceGraph,
  InheritedMember,
  AvailableMember,
  EuInformation,
  NodeIdAssignment,
  ReleaseStatus,
  TypeDetails,
  TypeTreeItem,
  RestoreReport,
  SampleNodeSet,
  ImportedModelDesign,
  ValidationOptions,
} from '../types/nodeset';
import type { NetworkGraph } from '../types/network';

/** Frontend が処理するメニュー項目の操作（Rust 側 `menu::ACTIONS`） */
export const MENU_ACTIONS = [
  'new',
  'open',
  'save',
  'saveAs',
  'importNodes',
  'exportNodes',
  'addFromCsv',
  'openModelDesign',
  'compare',
  'undo',
  'redo',
  'copyNodes',
  'pasteNodes',
  'duplicate',
  'remove',
  'search',
  'modelInfo',
  'referenceNodeSets',
  'cloudLibrary',
  'validationOptions',
  'networkView',
  'exportNodeIds',
  'assignNodeIds',
  'help',
  'openSample',
  'clearRecent',
] as const;
export type MenuAction = (typeof MENU_ACTIONS)[number];

export async function getAppVersion(): Promise<string> {
  return invoke<string>('get_app_version');
}

/** NodeSet2.xml を開いて編集対象にし、エディタの状態を取得する */
export async function openNodeSet(path: string): Promise<EditorView> {
  return invoke<EditorView>('open_nodeset', { path });
}

/** 名前空間 URI を指定して空の NodeSet を新規作成し、編集対象にする */
export async function createNodeSet(namespaceUri: string): Promise<EditorView> {
  return invoke<EditorView>('create_nodeset', { namespaceUri });
}

/** 編集コマンドを適用する */
export async function applyEdit(edit: Edit): Promise<EditorView> {
  return invoke<EditorView>('apply_edit', { edit });
}

/** 開いているファイルへ上書き保存する */
export async function saveNodeSet(): Promise<EditorView> {
  return invoke<EditorView>('save_nodeset');
}

/** 指定したパスへ保存し、以後の保存先にする */
export async function saveNodeSetAs(path: string): Promise<EditorView> {
  return invoke<EditorView>('save_nodeset_as', { path });
}

export async function undo(): Promise<EditorView> {
  return invoke<EditorView>('undo');
}

export async function redo(): Promise<EditorView> {
  return invoke<EditorView>('redo');
}

/** NodeSet2.xml を参照用に読み込む（編集・保存の対象にはならない） */
export async function loadReferenceNodeSet(path: string): Promise<EditorView> {
  return invoke<EditorView>('load_reference_nodeset', { path });
}

/** 前回読み込んでいた参照用 NodeSet を読み込み直す */
export async function restoreReferenceNodeSets(): Promise<RestoreReport> {
  return invoke<RestoreReport>('restore_reference_nodesets');
}

/** `namespaceUri` を定義する参照用 NodeSet を外す */
export async function removeReferenceNodeSet(namespaceUri: string): Promise<EditorView> {
  return invoke<EditorView>('remove_reference_nodeset', { namespaceUri });
}

/** NodeSet2.xml をノードの取り込み元として読み込む（前に読み込んだものと置き換える） */
export async function openImportSource(path: string): Promise<ImportSource> {
  return invoke<ImportSource>('open_import_source', { path });
}

/** 取り込み元のノードを子孫ごと取り込む（親が null なら既定の場所に置く） */
export async function importNodes(
  nodeIds: string[],
  parent: ParentLink | null,
): Promise<EditorView> {
  return invoke<EditorView>('import_nodes', { nodeIds, parent });
}

/** ノードを子孫ごとコピーし、コピーした（最上位の）ノードの数を返す */
export async function copyNodes(nodeIds: string[]): Promise<number> {
  return invoke<number>('copy_nodes', { nodeIds });
}

/** コピーしたノードを `parent` の下（null なら最上位）に貼り付ける。別の NodeSet にも貼り付けられる */
export async function pasteNodes(parent: string | null): Promise<EditorView> {
  return invoke<EditorView>('paste_nodes', { parent });
}

/** CSV の各行から作るノードと、作れない理由を調べる（NodeSet は変えない） */
export async function previewCsvNodes(path: string): Promise<CsvRow[]> {
  return invoke<CsvRow[]>('preview_csv_nodes', { path });
}

/** CSV の問題の無い行のノードを作る */
export async function addCsvNodes(path: string): Promise<EditorView> {
  return invoke<EditorView>('add_csv_nodes', { path });
}

/** UA-ModelCompiler 形式の NodeId 一覧 CSV を `path` に書き出す */
export async function exportNodeIdCsv(path: string): Promise<void> {
  await invoke('export_node_id_csv_file', { path });
}

/** `path` の NodeId 一覧 CSV に合わせた NodeId の割り当てを調べる（NodeSet は変えない） */
export async function previewNodeIdAssignment(path: string): Promise<NodeIdAssignment> {
  return invoke<NodeIdAssignment>('preview_node_id_assignment', { path });
}

/** `path` の NodeId 一覧 CSV に合わせて NodeId を変える */
export async function assignNodeIds(path: string): Promise<EditorView> {
  return invoke<EditorView>('assign_node_ids', { path });
}

/** 開いている NodeSet と `path` の NodeSet2.xml のノードの違いを調べる */
export async function compareNodeSet(path: string): Promise<NodeSetComparison> {
  return invoke<NodeSetComparison>('compare_nodeset', { path });
}

/**
 * `nodeIds` のノードとその子孫（空ならすべて）の一覧を、`format` で `path` に書き出す。
 * ReleaseStatus が `excluded` のノードと、それに依存するノードは書かない
 */
export async function exportNodesTable(
  nodeIds: string[],
  format: ExportFormat,
  excluded: ReleaseStatus[],
  path: string,
): Promise<void> {
  await invoke('export_nodes_table', { nodeIds, format, excluded, path });
}

/** 指定ノードを中心とした参照関係グラフを取得する */
export async function getReferenceGraph(nodeId: string): Promise<ReferenceGraph> {
  return invoke<ReferenceGraph>('get_reference_graph', { nodeId });
}

/** 型が上位の型・Interface から継承した子ノード */
export async function getInheritedMembers(nodeId: string): Promise<InheritedMember[]> {
  return invoke<InheritedMember[]>('get_inherited_members', { nodeId });
}

/** Object・Variable に追加できる、型のインスタンス宣言（Optional・Placeholder など） */
export async function getAvailableMembers(nodeId: string): Promise<AvailableMember[]> {
  return invoke<AvailableMember[]>('get_available_members', { nodeId });
}

/** NodeSet の型と、その上位の型の継承関係。`includeReferences` なら参照用 NodeSet の型もすべて入れる */
export async function getTypeHierarchy(includeReferences: boolean): Promise<TypeTreeItem[]> {
  return invoke<TypeTreeItem[]>('get_type_hierarchy', { includeReferences });
}

/** 型（参照用 NodeSet の型を含む）の内容。閲覧用 */
export async function getTypeDetails(nodeId: string): Promise<TypeDetails> {
  return invoke<TypeDetails>('get_type_details', { nodeId });
}

/** UA Cloud Library の API キーを設定してあるか */
export async function hasCloudApiKey(): Promise<boolean> {
  return invoke<boolean>('has_cloud_api_key');
}

/** UA Cloud Library の API キーをキーチェーンに覚える（空なら忘れる） */
export async function setCloudApiKey(key: string): Promise<void> {
  await invoke('set_cloud_api_key', { key });
}

/** UA Cloud Library で `query` の語を含む NodeSet を探す（`offset` 件目から） */
export async function searchCloudLibrary(query: string, offset: number): Promise<CloudNodeSet[]> {
  return invoke<CloudNodeSet[]>('search_cloud_library', { query, offset });
}

/** UA Cloud Library から NodeSet をダウンロードし、置いたファイルのパスを返す */
export async function downloadCloudNodeSet(identifier: number): Promise<string> {
  return invoke<string>('download_cloud_nodeset', { identifier });
}

/** 検証の設定 */
export async function getValidationOptions(): Promise<ValidationOptions> {
  return invoke<ValidationOptions>('get_validation_options');
}

/** 検証の設定を変えて覚える。開いている NodeSet があれば、検証し直した状態を返す */
export async function setValidationOptions(
  options: ValidationOptions,
): Promise<EditorView | null> {
  return invoke<EditorView | null>('set_validation_options', { options });
}

/** EngineeringUnits に選べる単位（UNECE） */
export async function getUnits(): Promise<EuInformation[]> {
  return invoke<EuInformation[]>('get_units');
}

/** ファイル選択ダイアログを開き、選択された NodeSet2.xml のパスを返す（キャンセル時は null） */
const NODESET_FILTERS = [{ name: 'NodeSet2 XML', extensions: ['xml'] }];

export async function pickNodeSetFile(): Promise<string | null> {
  return open({ multiple: false, directory: false, filters: NODESET_FILTERS });
}

/** CSV ファイルの選択ダイアログを開き、選ばれたパスを返す（キャンセル時は null） */
export async function pickCsvFile(): Promise<string | null> {
  return open({
    multiple: false,
    directory: false,
    filters: [{ name: 'CSV', extensions: ['csv'] }],
  });
}

/** 保存先選択ダイアログを開き、選ばれたパスを返す（キャンセル時は null） */
export async function pickSavePath(defaultPath?: string): Promise<string | null> {
  return save({ defaultPath, filters: NODESET_FILTERS });
}

const EXPORT_FILTERS: Record<ExportFormat, { name: string; extensions: string[] }> = {
  csv: { name: 'CSV', extensions: ['csv'] },
  markdown: { name: 'Markdown', extensions: ['md'] },
  nodeSet: { name: 'NodeSet2 XML', extensions: ['xml'] },
  xmlSchema: { name: 'XML Schema', extensions: ['xsd'] },
  jsonSchema: { name: 'JSON Schema', extensions: ['json'] },
  modelDesign: { name: 'ModelDesign XML', extensions: ['xml'] },
  binarySchema: { name: 'OPC Binary Schema', extensions: ['bsd'] },
};

/** 書き出し先選択ダイアログを開き、選ばれたパスを返す（キャンセル時は null） */
export async function pickExportPath(
  format: ExportFormat,
  defaultPath?: string,
): Promise<string | null> {
  return save({ defaultPath, filters: [EXPORT_FILTERS[format]] });
}

/**
 * ウィンドウを閉じる要求（閉じるボタン・Cmd+Q）を監視する。
 * handler が false を返すと閉じるのを取りやめる。戻り値は監視を解除する関数
 */
export async function onCloseRequested(handler: () => Promise<boolean>): Promise<() => void> {
  return getCurrentWindow().onCloseRequested(async (event) => {
    if (!(await handler())) {
      event.preventDefault();
    }
  });
}

/** ネットワーク図のウインドウのラベル（Rust 側 `network_window::NETWORK_LABEL`） */
const NETWORK_WINDOW_LABEL = 'network';

/** このウインドウがネットワーク図のウインドウか（Tauri の外では false） */
export function isNetworkWindow(): boolean {
  try {
    return getCurrentWindow().label === NETWORK_WINDOW_LABEL;
  } catch {
    return false;
  }
}

/** ネットワーク図のウインドウを開く（すでに開いていれば前面に出す） */
export async function openNetworkWindow(title: string): Promise<void> {
  return invoke<void>('open_network_window', { title });
}

/** 開いている NodeSet と参照用 NodeSet をまとめた、ネットワーク図のデータ */
export async function getNetworkGraph(): Promise<NetworkGraph> {
  return invoke<NetworkGraph>('get_network_graph');
}

/** PNG の保存先選択ダイアログを開き、選ばれたパスを返す（キャンセル時は null） */
export async function pickImagePath(defaultPath: string): Promise<string | null> {
  return save({ defaultPath, filters: [{ name: 'PNG', extensions: ['png'] }] });
}

/** 画面で作った画像を `path` に保存する */
export async function saveImage(path: string, data: Uint8Array): Promise<void> {
  return invoke<void>('save_image', { path, data: Array.from(data) });
}

/** このウインドウが前面に来たときに handler を呼ぶ。戻り値は監視を解除する関数 */
export async function onWindowFocus(handler: () => void): Promise<() => void> {
  return getCurrentWindow().onFocusChanged(({ payload: focused }) => {
    if (focused) {
      handler();
    }
  });
}

/** 警告付きの確認ダイアログ（文言は表示言語に合わせて呼び出し側が用意する） */
export async function confirm({
  title,
  message,
  okLabel,
  cancelLabel,
}: ConfirmDialog): Promise<boolean> {
  return ask(message, { title, kind: 'warning', okLabel, cancelLabel });
}

/** 同梱のサンプル NodeSet を、保存先の無い新しいドキュメントとして開く */
export async function openSampleNodeSet(): Promise<SampleNodeSet> {
  return invoke<SampleNodeSet>('open_sample_nodeset');
}

/** UA-ModelCompiler の ModelDesign XML の選択ダイアログを開き、選ばれたパスを返す（キャンセル時は null） */
export async function pickModelDesignFile(): Promise<string | null> {
  return open({
    multiple: false,
    directory: false,
    filters: [{ name: 'ModelDesign XML', extensions: ['xml'] }],
  });
}

/** ModelDesign XML から NodeSet を作り、保存先の無い新しいドキュメントとして開く */
export async function openModelDesign(path: string): Promise<ImportedModelDesign> {
  return invoke<ImportedModelDesign>('open_model_design', { path });
}

/** ヘルプなど、Frontend が処理するメニュー項目が選ばれるのを監視する。戻り値は監視を解除する関数 */
export async function onMenuAction(handler: (action: MenuAction) => void): Promise<() => void> {
  return listen<string>('menu-action', ({ payload }) => {
    if ((MENU_ACTIONS as readonly string[]).includes(payload)) {
      handler(payload as MenuAction);
    }
  });
}

/** 最近使ったファイル（新しい順）。macOS のメニューの「最近使ったファイルを開く」もこの一覧にする */
export async function getRecentFiles(): Promise<string[]> {
  return invoke<string[]>('get_recent_files');
}

/** 最近使ったファイルを忘れる */
export async function clearRecentFiles(): Promise<void> {
  await invoke('clear_recent_files');
}

/** macOS のメニューの「最近使ったファイルを開く」で選ばれたファイルを受け取る */
export async function onOpenRecent(handler: (path: string) => void): Promise<() => void> {
  return listen<string>('menu-open-recent', ({ payload }) => handler(payload));
}

/** メニューバーの項目のうち、今使えるものを知らせる */
export async function setMenuState(enabled: Partial<Record<MenuAction, boolean>>): Promise<void> {
  await invoke('set_menu_state', { enabled });
}

/** メニューバーの表示言語を切り替える */
export async function setMenuLanguage(language: Language): Promise<void> {
  await invoke('set_menu_language', { language });
}
