import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { AddReferenceForm } from './components/AddReferenceForm';
import { AddTopLevelNodeForm, type NewTopLevelNode } from './components/AddTopLevelNodeForm';
import { NewNodeSetDialog } from './components/NewNodeSetDialog';
import { ModelInfoDialog } from './components/ModelInfoDialog';
import { MenuBar } from './components/MenuBar';
import { MultiNodeActions } from './components/MultiNodeActions';
import { ReferenceNodeSetsDialog } from './components/ReferenceNodeSetsDialog';
import { ValidationOptionsDialog } from './components/ValidationOptionsDialog';
import { CloudLibraryDialog } from './components/CloudLibraryDialog';
import { ImportNodesDialog } from './components/ImportNodesDialog';
import { ExportDialog, type ExportScope } from './components/ExportDialog';
import { HelpDialog } from './components/HelpDialog';
import { CsvNodesDialog } from './components/CsvNodesDialog';
import { NodeIdAssignmentDialog } from './components/NodeIdAssignmentDialog';
import { ComparisonPane } from './components/ComparisonPane';
import {
  NodeActions,
  type NewChild,
  type NewParent,
  type NodeAttributesUpdate,
} from './components/NodeActions';
import { MethodArgumentsForm } from './components/MethodArgumentsForm';
import { DataTypeDefinitionForm } from './components/DataTypeDefinitionForm';
import { NodeDetails } from './components/NodeDetails';
import { VariableAttributesForm } from './components/VariableAttributesForm';
import { ModellingRuleForm, TypeAttributesForm } from './components/TypeAttributesForm';
import { SupertypeForm } from './components/SupertypeForm';
import { NodeMetadataForm } from './components/NodeMetadataForm';
import { AccessForm } from './components/AccessForm';
import { DesignNotesForm } from './components/DesignNotesForm';
import { StateMachineForm, type NewState, type NewTransition } from './components/StateMachineForm';
import { EventNotifierForm, ExecutableForm } from './components/InstanceAttributesForm';
import { TypeMembersForm } from './components/TypeMembersForm';
import { InheritedMembers } from './components/InheritedMembers';
import { AnalogPropertiesForm } from './components/AnalogPropertiesForm';
import { TypeHierarchyView } from './components/TypeHierarchyView';
import { TypeDetailsPanel } from './components/TypeDetailsPanel';
import { useLoaded } from './hooks/useLoaded';
import { NodeTree } from './components/NodeTree';
import { ReferenceGraphView } from './components/ReferenceGraphView';
import { namespacePrefix, nodeLabel } from './components/format';
import {
  addCsvNodes,
  assignNodeIds,
  exportNodeIdCsv,
  previewNodeIdAssignment,
  applyEdit,
  compareNodeSet,
  confirm,
  copyNodes,
  createNodeSet,
  exportNodesTable,
  getInheritedMembers,
  getAvailableMembers,
  getReferenceGraph,
  getTypeHierarchy,
  getTypeDetails,
  getUnits,
  getValidationOptions,
  setValidationOptions,
  hasCloudApiKey,
  setCloudApiKey,
  searchCloudLibrary,
  downloadCloudNodeSet,
  importNodes,
  loadReferenceNodeSet,
  openImportSource,
  previewCsvNodes,
  pickCsvFile,
  pickExportPath,
  onCloseRequested,
  MENU_ACTIONS,
  onMenuAction,
  openNodeSet,
  openSampleNodeSet,
  openModelDesign,
  pickModelDesignFile,
  pasteNodes,
  pickNodeSetFile,
  pickSavePath,
  redo,
  removeReferenceNodeSet,
  restoreReferenceNodeSets,
  saveNodeSet,
  saveNodeSetAs,
  setMenuLanguage,
  setMenuState,
  undo,
  type MenuAction,
  getRecentFiles,
  clearRecentFiles,
  onOpenRecent,
} from './services/tauriClient';
import { useI18n } from './i18n/I18nProvider';
import { describeError, type Localized } from './i18n/describeError';
import { LANGUAGES, type Language, type Messages } from './i18n/messages';
import type {
  AnalogView,
  Argument,
  ArgumentDirection,
  CsvRow,
  NodeIdAssignment,
  ReleaseStatus,
  DataTypeField,
  EditorView,
  ExportFormat,
  ImportSource,
  MemberChoice,
  ModellingRule,
  ModelTableEntry,
  NodeMetadata,
  AccessAttributes,
  DesignNotes,
  NodeSetComparison,
  Reference,
  ReferenceGraph,
  TypeAttributesUpdate,
  UANode,
  VariableUpdate,
  ValidationOptions,
  CloudNodeSet,
} from './types/nodeset';
import { CLOUD_PAGE_SIZE } from './types/nodeset';

interface OpenedFile {
  /** 新規作成して一度も保存していなければ null */
  path: string | null;
  fileName: string | null;
  /** ファイルを開くたびに増え、ツリーの展開状態をリセットするキーに使う */
  revision: number;
}

type DetailsTab = 'attributes' | 'graph';
type TreeTab = 'nodes' | 'types';

const TYPE_CLASSES: ReadonlySet<string> = new Set([
  'ObjectType',
  'VariableType',
  'DataType',
  'ReferenceType',
]);

/** どの選択・どの版の View に対するグラフ取得結果か（古い応答を捨てるためのキー付き） */
interface GraphResult {
  key: string;
  graph?: ReferenceGraph;
  error?: Localized;
}

function nodeIds(nodes: UANode[]): string[] {
  return nodes.map((node) => node.nodeId);
}

/**
 * Tauri のイベントの監視を登録し、解除する関数を返す（useEffect の後始末に使う）。
 * 登録が終わる前に解除されたら、登録が終わったところで解除する。
 * Tauri 外（ブラウザでの表示確認など）では登録できないが、編集機能はそのまま使える
 */
function listenWhileMounted(registration: Promise<() => void>): () => void {
  let disposed = false;
  let unlisten: (() => void) | undefined;
  registration.then(
    (stop) => {
      if (disposed) {
        stop();
      } else {
        unlisten = stop;
      }
    },
    () => {},
  );
  return () => {
    disposed = true;
    unlisten?.();
  };
}

function baseName(path: string): string {
  return path.slice(Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1);
}

/** 開いているファイルの隣に、拡張子を書き出す形式のものに替えて置くパス（未保存なら nodes） */
function exportPathFor(path: string | null, format: ExportFormat): string {
  // NodeSet2.xml は開いているファイルを上書きしないよう、別の名前にする
  const extension = {
    csv: 'csv',
    markdown: 'md',
    nodeSet: 'subset.xml',
    xmlSchema: 'xsd',
    jsonSchema: 'schema.json',
    modelDesign: 'ModelDesign.xml',
    binarySchema: 'Types.bsd',
  }[format];
  return path === null ? `nodes.${extension}` : withExtension(path, extension);
}

/** ReleaseStatus が Draft・Deprecated のノードの数 */
function releaseCountsOf(nodes: UANode[]): { Draft: number; Deprecated: number } {
  const count = (status: ReleaseStatus) =>
    nodes.filter((node) => node.releaseStatus === status).length;
  return { Draft: count('Draft'), Deprecated: count('Deprecated') };
}

/** 開いているファイルの隣に置く NodeId 一覧 CSV のパス（未保存なら NodeIds.csv） */
function nodeIdCsvPathFor(path: string | null): string {
  return path === null ? 'NodeIds.csv' : withExtension(path, 'NodeIds.csv');
}

/** `path` の拡張子を `extension` に替えたパス */
function withExtension(path: string, extension: string): string {
  const name = baseName(path);
  const dot = name.lastIndexOf('.');
  const stem = dot > 0 ? name.slice(0, dot) : name;
  return `${path.slice(0, path.length - name.length)}${stem}.${extension}`;
}

/** テキスト入力欄（フォーム要素・編集可能領域）の中か */
function isTextInput(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    target.closest('input, textarea, select, [contenteditable="true"]') !== null
  );
}

/** キー入力に割り当てた操作（メニューの操作の一部） */
type ShortcutAction = Extract<
  MenuAction,
  'save' | 'saveAs' | 'undo' | 'redo' | 'copyNodes' | 'pasteNodes' | 'duplicate' | 'remove' | 'search'
>;

/**
 * キー入力に割り当てた操作（割り当てが無ければ null）。
 * テキスト入力欄の中の取り消し・コピー・貼り付け・削除と、画面の文字を選んでいるときのコピーは
 * ブラウザ標準に任せる
 */
function shortcutAction(event: KeyboardEvent): ShortcutAction | null {
  const inText = isTextInput(event.target);
  if (!(event.metaKey || event.ctrlKey)) {
    return !inText && (event.key === 'Delete' || event.key === 'Backspace') ? 'remove' : null;
  }
  const key = event.key.toLowerCase();
  if (key === 's') {
    return event.shiftKey ? 'saveAs' : 'save';
  }
  if (key === 'f') {
    return 'search';
  }
  if (inText) {
    return null;
  }
  switch (key) {
    case 'z':
      return event.shiftKey ? 'redo' : 'undo';
    case 'c':
      return window.getSelection()?.isCollapsed === false ? null : 'copyNodes';
    case 'v':
      return 'pasteNodes';
    case 'd':
      return 'duplicate';
    default:
      return null;
  }
}

export function App() {
  const { language, setLanguage, t } = useI18n();
  const [file, setFile] = useState<OpenedFile | null>(null);
  const [view, setView] = useState<EditorView | null>(null);
  /** View が更新されるたびに増え、編集フォームを最新の値で作り直すキーに使う */
  const [viewVersion, setViewVersion] = useState(0);
  /** 選んだノード（複数選択していなければ 1 つ）。最後のものが操作の対象になる */
  const [selectedNodeIds, setSelectedNodeIds] = useState<string[]>([]);
  const setSelectedNodeId = useCallback(
    (nodeId: string | null) => setSelectedNodeIds(nodeId === null ? [] : [nodeId]),
    [],
  );
  const [status, setStatusState] = useState<Localized>(() => (m: Messages) => m.ready);
  const [error, setErrorState] = useState<Localized | null>(null);
  // 関数を state に入れるため、更新関数として解釈されないよう包んで渡す
  const setStatus = useCallback((next: Localized) => setStatusState(() => next), []);
  const setError = useCallback((next: Localized | null) => setErrorState(() => next), []);
  /** 失敗の理由を表示する（Backend のエラーは表示言語で） */
  const showError = useCallback((err: unknown) => setError(describeError(err)), [setError]);

  useEffect(() => {
    // Tauri 外（ブラウザでの表示確認など）では切り替えられないが、画面の表示には影響しない
    setMenuLanguage(language).catch(() => {});
  }, [language]);
  const [detailsTab, setDetailsTab] = useState<DetailsTab>('attributes');
  const [treeTab, setTreeTab] = useState<TreeTab>('nodes');
  // 型階層に参照用 NodeSet の型も出すか
  const [includeReferenceTypes, setIncludeReferenceTypes] = useState(false);
  // 内容を閲覧している型と、そのとき選んでいたノード（選び直したら閲覧をやめる）
  const [viewedType, setViewedType] = useState<{ nodeId: string; selection: string } | null>(null);
  /** 新規作成ダイアログの状態（閉じていれば null） */
  const [newDialog, setNewDialog] = useState<{ error?: Localized } | null>(null);
  /** モデル情報ダイアログの状態（閉じていれば null） */
  const [modelDialog, setModelDialog] = useState<{ error?: Localized } | null>(null);
  /** 参照 NodeSet ダイアログの状態（閉じていれば null） */
  const [referenceDialog, setReferenceDialog] = useState<{ error?: Localized } | null>(null);
  /** UA Cloud Library のダイアログ（API キーの有無・検索結果・通信中か・前回の失敗の理由） */
  const [cloudDialog, setCloudDialog] = useState<{
    hasApiKey: boolean;
    query: string;
    results: CloudNodeSet[] | null;
    canLoadMore: boolean;
    busy: boolean;
    error?: Localized;
  } | null>(null);
  /** 検証の設定のダイアログ（開いたときの設定と、前回の適用に失敗した理由） */
  const [validationDialog, setValidationDialog] = useState<{
    options: ValidationOptions;
    error?: Localized;
  } | null>(null);
  /** ノードの取り込みダイアログの状態（閉じていれば null） */
  const [importDialog, setImportDialog] = useState<{ error?: Localized } | null>(null);
  /** CSV からのノード追加ダイアログの状態（閉じていれば null） */
  const [csvDialog, setCsvDialog] = useState<{
    path: string;
    rows: CsvRow[] | null;
    error?: Localized;
  } | null>(null);
  /** NodeId 一覧 CSV に合わせるダイアログの状態（閉じていれば null） */
  const [nodeIdDialog, setNodeIdDialog] = useState<{
    path: string;
    plan: NodeIdAssignment | null;
    error?: Localized;
  } | null>(null);
  /** ノードの書き出しダイアログの状態（閉じていれば null） */
  const [exportDialog, setExportDialog] = useState<{ error?: Localized } | null>(null);
  /** 別のファイルと比べた結果（比べたファイルのパスと違い。閉じていれば null） */
  const [comparison, setComparison] = useState<{
    path: string;
    result: NodeSetComparison;
  } | null>(null);
  /** コピーしたノードの数（コピーしていなければ 0）。別の NodeSet を開いても貼り付けられる */
  const [copiedCount, setCopiedCount] = useState(0);
  /** ヘルプを開いているか */
  const [helpOpen, setHelpOpen] = useState(false);
  /** ノードを取り込む元の NodeSet（ダイアログを閉じても覚えておく） */
  const [importSource, setImportSource] = useState<ImportSource | null>(null);
  /** ファイル名（未保存の新規 NodeSet は「無題」） */
  const fileLabel = file ? (file.fileName ?? t.untitled) : null;
  const [graphResult, setGraphResult] = useState<GraphResult | null>(null);

  /** View を表示する。`keepSelection` なら、編集で注目するノードがあっても選択を変えない */
  const showView = useCallback(
    (next: EditorView, keepSelection = false) => {
      setView(next);
      setViewVersion((version) => version + 1);
      if (next.focusNodeId && !keepSelection) {
        setSelectedNodeId(next.focusNodeId);
      }
      setError(null);
    },
    [setError, setSelectedNodeId],
  );

  /** 編集系の操作を実行する。`null` を返した場合（キャンセル）は何もしない */
  const runEdit = useCallback(
    async (action: () => Promise<EditorView | null>, keepSelection = false) => {
      try {
        const next = await action();
        if (next) {
          showView(next, keepSelection);
        }
      } catch (err) {
        showError(err);
      }
    },
    [showView, showError],
  );

  /** 最近使ったファイル（新しい順のパス）。macOS のメニューの一覧も Backend が同じものにする */
  const [recentFiles, setRecentFiles] = useState<string[]>([]);
  const refreshRecentFiles = useCallback(async () => {
    try {
      setRecentFiles(await getRecentFiles());
    } catch {
      // 読めなくても、ファイルを開く・保存する操作には影響しない
    }
  }, []);
  useEffect(() => {
    void refreshRecentFiles();
  }, [refreshRecentFiles]);

  /** 未保存の変更があれば、破棄してよいか尋ねる（破棄しないなら false） */
  const mayDiscard = async () =>
    !(fileLabel && view?.dirty) || (await confirm(t.discardDialog(fileLabel)));

  /** `path` の NodeSet を開く。`choosePath` なら、開く前に未保存の確認とファイルの選択をする */
  const openPath = async (choosePath: () => Promise<string | null>) => {
    let fileName: string | null = null;
    try {
      if (!(await mayDiscard())) {
        return;
      }
      const path = await choosePath();
      if (path === null) {
        return;
      }
      const name = baseName(path);
      fileName = name;
      setStatus((m) => m.loading(name));
      const next = await openNodeSet(path);
      setFile((previous) => ({
        path,
        fileName: name,
        revision: (previous?.revision ?? 0) + 1,
      }));
      showView(next);
      setSelectedNodeId(null);
      setComparison(null);
      const count = next.overview.nodes.length;
      setStatus((m) => m.loaded(count, name));
      void refreshRecentFiles();
    } catch (err) {
      const reason = describeError(err);
      const failedFile = fileName;
      setError((m) => (failedFile ? m.failedToOpen(failedFile, reason(m)) : reason(m)));
      setStatus((m) => m.ready);
    }
  };

  const handleOpen = () => openPath(pickNodeSetFile);
  /** 「最近使ったファイルを開く」で選んだファイルを開く */
  const handleOpenRecent = (path: string) => openPath(async () => path);
  const openRecent = useRef(handleOpenRecent);
  openRecent.current = handleOpenRecent;
  useEffect(
    () => listenWhileMounted(onOpenRecent((path) => void openRecent.current(path))),
    [],
  );

  const handleClearRecent = async () => {
    try {
      await clearRecentFiles();
      setRecentFiles([]);
    } catch (err) {
      showError(err);
    }
  };

  const handleNew = async () => {
    try {
      if (fileLabel && view?.dirty && !(await confirm(t.discardDialog(fileLabel)))) {
        return;
      }
      setNewDialog({});
    } catch (err) {
      showError(err);
    }
  };

  /** 同梱のサンプル NodeSet を、保存先の無い新しいドキュメントとして開く */
  const handleOpenSample = async () => {
    try {
      if (fileLabel && view?.dirty && !(await confirm(t.discardDialog(fileLabel)))) {
        return;
      }
      const { name, view: next } = await openSampleNodeSet();
      setHelpOpen(false);
      setFile((previous) => ({
        path: null,
        fileName: name,
        revision: (previous?.revision ?? 0) + 1,
      }));
      showView(next);
      setSelectedNodeId(null);
      setComparison(null);
      setStatus((m) => m.sampleOpened(name));
    } catch (err) {
      showError(err);
    }
  };

  /** UA-ModelCompiler の ModelDesign XML から NodeSet を作り、保存先の無い新しいドキュメントとして開く */
  const handleOpenModelDesign = async () => {
    try {
      if (fileLabel && view?.dirty && !(await confirm(t.discardDialog(fileLabel)))) {
        return;
      }
      const path = await pickModelDesignFile();
      if (path === null) {
        return;
      }
      const { name, view: next, unresolved } = await openModelDesign(path);
      setFile((previous) => ({
        path: null,
        fileName: name,
        revision: (previous?.revision ?? 0) + 1,
      }));
      showView(next);
      setSelectedNodeId(null);
      setComparison(null);
      setStatus((m) => m.modelDesignOpened(name, baseName(path), unresolved));
    } catch (err) {
      showError(err);
    }
  };

  /** 新規作成する。失敗したらダイアログを開いたまま理由を表示する */
  const handleCreate = async (namespaceUri: string) => {
    try {
      const next = await createNodeSet(namespaceUri);
      setNewDialog(null);
      setFile((previous) => ({
        path: null,
        fileName: null,
        revision: (previous?.revision ?? 0) + 1,
      }));
      showView(next);
      setSelectedNodeId(null);
      setComparison(null);
      setStatus((m) => m.created);
    } catch (err) {
      setNewDialog({ error: describeError(err) });
    }
  };

  /** 名前空間とモデル表を更新する。失敗したらダイアログを開いたまま理由を表示する */
  const handleUpdateModelInfo = async (namespaceUris: string[], models: ModelTableEntry[]) => {
    try {
      const next = await applyEdit({ type: 'updateModelInfo', namespaceUris, models });
      setModelDialog(null);
      showView(next);
    } catch (err) {
      setModelDialog({ error: describeError(err) });
    }
  };

  /** この NodeSet の名前空間の NamespaceMetadata を作り（更新し）、そのノードを選ぶ */
  const handleAddNamespaceMetadata = async () => {
    try {
      const next = await applyEdit({ type: 'addNamespaceMetadata' });
      setModelDialog(null);
      showView(next);
    } catch (err) {
      setModelDialog({ error: describeError(err) });
    }
  };

  /** 参照用 NodeSet を読み込む・外す。結果はダイアログを開いたまま表示する */
  const changeReferences = async (action: () => Promise<EditorView | null>) => {
    try {
      const next = await action();
      if (next) {
        showView(next);
        setReferenceDialog({});
      }
    } catch (err) {
      setReferenceDialog({ error: describeError(err) });
    }
  };

  const handleLoadReference = () =>
    changeReferences(async () => {
      const path = await pickNodeSetFile();
      return path === null ? null : loadReferenceNodeSet(path);
    });

  const handleRemoveReference = (namespaceUri: string) =>
    changeReferences(() => removeReferenceNodeSet(namespaceUri));

  /** ノードの取り込み元を選ぶ。失敗したらダイアログを開いたまま理由を表示する */
  const handlePickImportSource = async () => {
    try {
      const path = await pickNodeSetFile();
      if (path === null) {
        return;
      }
      setImportSource(await openImportSource(path));
      setImportDialog({});
    } catch (err) {
      setImportDialog({ error: describeError(err) });
    }
  };

  /** 選んだノードを子孫ごと取り込む。失敗したらダイアログを開いたまま理由を表示する */
  const handleImport = async (nodeIds: string[], parent: NewParent | null) => {
    try {
      const next = await importNodes(
        nodeIds,
        parent && { nodeId: parent.parent, referenceType: parent.referenceType },
      );
      setImportDialog(null);
      showView(next);
      setStatus((m) => m.nodesImported(nodeIds.length));
    } catch (err) {
      setImportDialog({ error: describeError(err) });
    }
  };

  /** `path` の NodeSet2.xml と比べ、違いを画面の下に表示する */
  const compareWith = async (path: string) => {
    try {
      const result = await compareNodeSet(path);
      setComparison({ path, result });
      setError(null);
      setStatus((m) => m.compared(result.name, result.nodes.length));
    } catch (err) {
      showError(err);
    }
  };

  /** 比べるファイルを選んで比べる（選ぶのをやめたら何もしない） */
  /** UA Cloud Library のダイアログを開く */
  const handleOpenCloudLibrary = async () => {
    try {
      const hasApiKey = await hasCloudApiKey();
      setCloudDialog({ hasApiKey, query: '', results: null, canLoadMore: false, busy: false });
    } catch (err) {
      showError(err);
    }
  };

  /** UA Cloud Library との通信。終わったら `work` の結果をダイアログに反映し、失敗したら理由を表示する */
  const cloudTask = async (work: () => Promise<Partial<NonNullable<typeof cloudDialog>>>) => {
    setCloudDialog((dialog) => dialog && { ...dialog, busy: true, error: undefined });
    try {
      const change = await work();
      setCloudDialog((dialog) => dialog && { ...dialog, ...change, busy: false });
    } catch (err) {
      const error = describeError(err);
      setCloudDialog((dialog) => dialog && { ...dialog, busy: false, error });
    }
  };

  const handleSaveCloudApiKey = (key: string) =>
    cloudTask(async () => {
      await setCloudApiKey(key);
      return { hasApiKey: await hasCloudApiKey() };
    });

  const handleSearchCloud = (query: string) =>
    cloudTask(async () => {
      const results = await searchCloudLibrary(query, 0);
      return { query, results, canLoadMore: results.length === CLOUD_PAGE_SIZE };
    });

  /** 検索結果の続きを読む */
  const handleLoadMoreCloud = (query: string, shown: CloudNodeSet[]) =>
    cloudTask(async () => {
      const more = await searchCloudLibrary(query, shown.length);
      return { results: [...shown, ...more], canLoadMore: more.length === CLOUD_PAGE_SIZE };
    });

  /** ダウンロードして参照用 NodeSet として読み込む（ダイアログは開いたまま） */
  const handleUseCloudAsReference = (nodeset: CloudNodeSet) =>
    cloudTask(async () => {
      const path = await downloadCloudNodeSet(nodeset.identifier);
      showView(await loadReferenceNodeSet(path), true);
      setStatus((m) => m.cloudReferenceLoaded(nodeset.title));
      return {};
    });

  /** ダウンロードして取り込み元にし、ノードの取り込みのダイアログを開く */
  const handleImportFromCloud = (nodeset: CloudNodeSet) =>
    cloudTask(async () => {
      const path = await downloadCloudNodeSet(nodeset.identifier);
      setImportSource(await openImportSource(path));
      setCloudDialog(null);
      setImportDialog({});
      return {};
    });

  /** 検証の設定を読み込んでダイアログを開く */
  const handleOpenValidationOptions = async () => {
    try {
      setValidationDialog({ options: await getValidationOptions() });
    } catch (err) {
      showError(err);
    }
  };

  /** 検証の設定を変える。開いている NodeSet は、選択を変えずに検証し直した結果を表示する */
  const handleApplyValidationOptions = async (options: ValidationOptions) => {
    try {
      const next = await setValidationOptions(options);
      if (next) {
        showView(next, true);
      }
      setValidationDialog(null);
    } catch (err) {
      const error = describeError(err);
      setValidationDialog((dialog) => dialog && { ...dialog, error });
    }
  };

  const handleCompare = async () => {
    try {
      const path = await pickNodeSetFile();
      if (path !== null) {
        await compareWith(path);
      }
    } catch (err) {
      showError(err);
    }
  };

  /** CSV ファイルを選び、各行から作るノードを確かめるダイアログを開く（選ぶのをやめたら何もしない） */
  const handleChooseCsv = async () => {
    let path: string | null = null;
    try {
      path = await pickCsvFile();
      if (path === null) {
        return;
      }
      setCsvDialog({ path, rows: await previewCsvNodes(path) });
    } catch (err) {
      if (path === null) {
        showError(err);
      } else {
        setCsvDialog({ path, rows: null, error: describeError(err) });
      }
    }
  };

  /** CSV の問題の無い行のノードを作る。失敗したらダイアログを開いたまま理由を表示する */
  const handleAddCsv = async (path: string, rows: CsvRow[] | null) => {
    try {
      const next = await addCsvNodes(path);
      setCsvDialog(null);
      showView(next);
      const count = rows?.filter((row) => row.problems.length === 0).length ?? 0;
      const name = baseName(path);
      setStatus((m) => m.csvNodesAdded(count, name));
    } catch (err) {
      setCsvDialog({ path, rows, error: describeError(err) });
    }
  };

  /** 書き出し先を選んで、UA-ModelCompiler 形式の NodeId 一覧 CSV を書き出す */
  const handleExportNodeIds = async () => {
    try {
      const path = await pickExportPath('csv', nodeIdCsvPathFor(file?.path ?? null));
      if (path === null) {
        return;
      }
      await exportNodeIdCsv(path);
      const name = baseName(path);
      setStatus((m) => m.exported(name));
    } catch (err) {
      showError(err);
    }
  };

  /** NodeId 一覧 CSV を選び、変える NodeId を確かめるダイアログを開く（選ぶのをやめたら何もしない） */
  const handleChooseNodeIdCsv = async () => {
    let path: string | null = null;
    try {
      path = await pickCsvFile();
      if (path === null) {
        return;
      }
      setNodeIdDialog({ path, plan: await previewNodeIdAssignment(path) });
    } catch (err) {
      if (path === null) {
        showError(err);
      } else {
        setNodeIdDialog({ path, plan: null, error: describeError(err) });
      }
    }
  };

  /** NodeId 一覧 CSV に合わせて NodeId を変える。失敗したらダイアログを開いたまま理由を表示する */
  const handleAssignNodeIds = async (path: string, plan: NodeIdAssignment | null) => {
    try {
      const next = await assignNodeIds(path);
      setNodeIdDialog(null);
      showView(next);
      const count = plan?.assigned.length ?? 0;
      const name = baseName(path);
      setStatus((m) => m.nodeIdsAssigned(count, name));
    } catch (err) {
      setNodeIdDialog({ path, plan, error: describeError(err) });
    }
  };

  /** 書き出し先を選んで、ノードの一覧を書き出す。失敗したらダイアログを開いたまま理由を表示する */
  const handleExport = async (
    scope: ExportScope,
    format: ExportFormat,
    excluded: ReleaseStatus[],
  ) => {
    try {
      const path = await pickExportPath(format, exportPathFor(file?.path ?? null, format));
      if (path === null) {
        return;
      }
      await exportNodesTable(scope === 'selected' ? selectedNodeIds : [], format, excluded, path);
      setExportDialog(null);
      const name = baseName(path);
      setStatus((m) => m.exported(name));
    } catch (err) {
      setExportDialog({ error: describeError(err) });
    }
  };

  // 前回読み込んでいた参照用 NodeSet を、起動時に一度だけ読み込み直す
  useEffect(() => {
    restoreReferenceNodeSets().then(
      ({ loaded, failed, view: restored }) => {
        if (restored) {
          showView(restored);
        }
        if (loaded.length > 0) {
          setStatus((m) => m.referencesRestored(loaded.length));
        }
        if (failed.length > 0) {
          const reasons = failed.map(({ error }) => describeError(error));
          setError((m) => m.referencesNotRestored(reasons.map((reason) => reason(m)).join(' / ')));
        }
      },
      // Tauri 外（ブラウザでの表示確認など）では読み込み直せないが、編集機能はそのまま使える
      () => {},
    );
  }, [showView, setStatus, setError]);

  const canUndo = view?.canUndo ?? false;
  const canRedo = view?.canRedo ?? false;
  const canSave = view?.dirty ?? false;
  const canSaveAs = file !== null && view !== null;
  const handleUndo = useCallback(() => runEdit(undo), [runEdit]);
  const handleRedo = useCallback(() => runEdit(redo), [runEdit]);

  /**
   * 保存する。内容は変わらないため View の版は進めず、編集フォームの入力途中の値を残す。
   * 読み込み時に取り込めなかった内容がある場合は、失われることを確認してから保存する。
   * 一度も保存していない新規 NodeSet は、上書き保存でも保存先を尋ねる
   */
  const handleSave = useCallback(
    async (asNewFile: boolean) => {
      const droppedContent = view?.droppedContent ?? [];
      const choosePath = asNewFile || !file?.path;
      try {
        const path = choosePath
          ? await pickSavePath(file?.path ?? file?.fileName ?? undefined)
          : file?.path;
        if (!path) {
          return;
        }
        if (droppedContent.length > 0 && !(await confirm(t.dataLossDialog(droppedContent)))) {
          return;
        }
        const next = choosePath ? await saveNodeSetAs(path) : await saveNodeSet();
        const name = baseName(path);
        setView(next);
        setFile((previous) => previous && { ...previous, path, fileName: name });
        setError(null);
        setStatus((m) => m.saved(name));
        if (choosePath) {
          void refreshRecentFiles();
        }
      } catch (err) {
        showError(err);
      }
    },
    [
      file?.path,
      file?.fileName,
      view?.droppedContent,
      t,
      setError,
      setStatus,
      showError,
      refreshRecentFiles,
    ],
  );

  /** クローズ要求のハンドラは一度だけ登録し、最新の未保存状態と文言はここから読む */
  const closeGuard = useRef<{ unsavedFileName: string | null; t: Messages }>({
    unsavedFileName: null,
    t,
  });
  useEffect(() => {
    closeGuard.current = { unsavedFileName: canSave ? fileLabel : null, t };
  }, [canSave, fileLabel, t]);

  useEffect(
    () =>
      listenWhileMounted(
        onCloseRequested(async () => {
          const { unsavedFileName, t: messages } = closeGuard.current;
          return unsavedFileName === null || confirm(messages.quitDialog(unsavedFileName));
        }),
      ),
    [],
  );

  const nodes = useMemo(() => view?.overview.nodes ?? [], [view]);
  /** NodeSet のノードと、参照用 NodeSet から使える型（選択肢と表示名に使う） */
  const knownNodes = useMemo(
    () => (view ? [...nodes, ...view.references.nodes] : nodes),
    [view, nodes],
  );
  const dataTypes = useMemo(
    () => knownNodes.filter((node) => node.nodeClass === 'DataType'),
    [knownNodes],
  );
  /** NodeId から NodeSet 内の index を引く表（同じ NodeId が複数あれば最初のもの） */
  const indexOf = useMemo(() => {
    const indexes = new Map<string, number>();
    nodes.forEach((node, index) => {
      if (!indexes.has(node.nodeId)) {
        indexes.set(node.nodeId, index);
      }
    });
    return indexes;
  }, [nodes]);
  /** 選んだノードのうち、NodeSet に残っているものの index（最後のものが操作の対象） */
  const selectedIndexes = selectedNodeIds.flatMap((nodeId) => {
    const index = indexOf.get(nodeId);
    return index === undefined ? [] : [index];
  });
  const selectedIndex =
    selectedIndexes.length > 0 ? selectedIndexes[selectedIndexes.length - 1] : -1;
  const multiSelection = selectedIndexes.length > 1 ? selectedIndexes.map((i) => nodes[i]) : null;
  const selectedNode = selectedIndex >= 0 ? nodes[selectedIndex] : null;
  const selectedValue = selectedIndex >= 0 ? (view?.overview.values[selectedIndex] ?? null) : null;
  const selectedDefinitionKind =
    selectedIndex >= 0 ? (view?.overview.definitionKinds[selectedIndex] ?? null) : null;
  const selectedArguments =
    selectedIndex >= 0 ? (view?.overview.methodArguments[selectedIndex] ?? null) : null;
  const selectedAnalog =
    selectedIndex >= 0 ? (view?.overview.analogItems[selectedIndex] ?? null) : null;
  const selectedStateMachine =
    selectedIndex >= 0 ? (view?.overview.stateMachines[selectedIndex] ?? null) : null;
  const selectedDeclaration =
    selectedIndex >= 0 ? (view?.overview.instanceDeclarations[selectedIndex] ?? null) : null;
  const issues = view?.overview.issues ?? [];
  const graphNodeId = selectedNode?.nodeId ?? null;
  const graphKey = `${graphNodeId}:${viewVersion}`;
  const inheritedTypeId =
    detailsTab === 'attributes' && !multiSelection && selectedNode && TYPE_CLASSES.has(selectedNode.nodeClass)
      ? selectedNode.nodeId
      : null;
  const inherited = useLoaded(
    inheritedTypeId === null ? null : `${inheritedTypeId}:${viewVersion}`,
    () => getInheritedMembers(inheritedTypeId!),
  );
  const instanceId =
    detailsTab === 'attributes' &&
    !multiSelection &&
    selectedNode &&
    (selectedNode.nodeClass === 'Object' || selectedNode.nodeClass === 'Variable')
      ? selectedNode.nodeId
      : null;
  const typeMembers = useLoaded(instanceId === null ? null : `${instanceId}:${viewVersion}`, () =>
    getAvailableMembers(instanceId!),
  );
  // 単位の一覧は変わらないので、アナログ値を初めて選んだときに一度だけ読む
  const [unitsWanted, setUnitsWanted] = useState(false);
  if (selectedAnalog && !multiSelection && detailsTab === 'attributes' && !unitsWanted) {
    setUnitsWanted(true);
  }
  const units = useLoaded(unitsWanted ? 'units' : null, getUnits);
  const hierarchy = useLoaded(
    view && treeTab === 'types' ? `${viewVersion}:${includeReferenceTypes}` : null,
    () => getTypeHierarchy(includeReferenceTypes),
  );
  const selectionKey = selectedNodeIds.join('|');
  const viewedTypeId =
    view && treeTab === 'types' && viewedType?.selection === selectionKey
      ? viewedType.nodeId
      : null;
  const typeDetails = useLoaded(
    viewedTypeId === null ? null : `${viewedTypeId}:${viewVersion}`,
    () => getTypeDetails(viewedTypeId!),
  );

  useEffect(() => {
    if (detailsTab !== 'graph' || graphNodeId === null) {
      return;
    }
    let current = true;
    getReferenceGraph(graphNodeId).then(
      (graph) => {
        if (current) {
          setGraphResult({ key: graphKey, graph });
        }
      },
      (err: unknown) => {
        if (current) {
          setGraphResult({ key: graphKey, error: describeError(err) });
        }
      },
    );
    return () => {
      current = false;
    };
  }, [detailsTab, graphNodeId, graphKey]);

  const handleUpdate = (node: UANode, update: NodeAttributesUpdate) =>
    runEdit(() => applyEdit({ type: 'updateNode', nodeId: node.nodeId, ...update }));

  /** 型を選んでいればそのインスタンスを、選んでいなければ既定の TypeDefinition のノードを追加する */
  const handleAddChild = (
    node: UANode,
    { nodeClass, browseName, referenceType, typeDefinition }: NewChild,
  ) => {
    const parent = { nodeId: node.nodeId, referenceType };
    return runEdit(() =>
      applyEdit(
        typeDefinition
          ? {
              type: 'instantiate',
              typeId: typeDefinition,
              ...(browseName && { browseName }),
              parent,
            }
          : { type: 'addNode', nodeClass, browseName: browseName ?? '', parent },
      ),
    );
  };

  const handleAddTopLevel = ({
    nodeClass,
    browseName,
    typeDefinition,
    supertype,
  }: NewTopLevelNode) =>
    runEdit(() =>
      applyEdit(
        typeDefinition
          ? { type: 'instantiate', typeId: typeDefinition, browseName }
          : { type: 'addTopLevelNode', nodeClass, browseName, ...(supertype && { supertype }) },
      ),
    );

  const handleAddTypeMembers = (node: UANode, members: MemberChoice[]) =>
    runEdit(() => applyEdit({ type: 'addTypeMembers', nodeId: node.nodeId, members }));

  const handleSetEventNotifier = (node: UANode, eventNotifier: number) =>
    runEdit(() => applyEdit({ type: 'setEventNotifier', nodeId: node.nodeId, eventNotifier }));

  const handleSetExecutable = (node: UANode, executable: boolean) =>
    runEdit(() => applyEdit({ type: 'setExecutable', nodeId: node.nodeId, executable }));

  // 状態・遷移を続けて足せるよう、型を選んだままにする
  const handleAddState = (node: UANode, state: NewState) =>
    runEdit(() => applyEdit({ type: 'addState', nodeId: node.nodeId, ...state }), true);

  const handleAddTransition = (node: UANode, transition: NewTransition) =>
    runEdit(() => applyEdit({ type: 'addTransition', nodeId: node.nodeId, ...transition }), true);

  const handleSetDesignNotes = (node: UANode, notes: DesignNotes) =>
    runEdit(() => applyEdit({ type: 'setDesignNotes', nodeId: node.nodeId, ...notes }));

  const handleUpdateAccess = (node: UANode, access: AccessAttributes) =>
    runEdit(() => applyEdit({ type: 'updateAccess', nodeId: node.nodeId, ...access }));

  const handleUpdateMetadata = (node: UANode, metadata: NodeMetadata) =>
    runEdit(() => applyEdit({ type: 'updateNodeMetadata', nodeId: node.nodeId, ...metadata }));

  const handleChangeSupertype = (node: UANode, supertype: string) =>
    runEdit(() => applyEdit({ type: 'changeSupertype', nodeId: node.nodeId, supertype }));

  const handleAddReference = (node: UANode, reference: Reference) =>
    runEdit(() => applyEdit({ type: 'addReference', nodeId: node.nodeId, ...reference }));

  const handleSetModellingRule = (node: UANode, rule: ModellingRule | null) =>
    runEdit(() =>
      applyEdit({ type: 'setModellingRule', nodeId: node.nodeId, ...(rule && { rule }) }),
    );

  const handleUpdateAnalog = (node: UANode, update: AnalogView) =>
    runEdit(() => applyEdit({ type: 'updateAnalogProperties', nodeId: node.nodeId, ...update }));

  const handleUpdateTypeAttributes = (node: UANode, update: TypeAttributesUpdate) =>
    runEdit(() => applyEdit({ type: 'updateTypeAttributes', nodeId: node.nodeId, ...update }));

  const handleUpdateVariable = (node: UANode, update: VariableUpdate) =>
    runEdit(() => applyEdit({ type: 'updateVariable', nodeId: node.nodeId, ...update }));

  const handleUpdateArguments = (node: UANode, direction: ArgumentDirection, args: Argument[]) =>
    runEdit(() =>
      applyEdit({
        type: 'updateMethodArguments',
        nodeId: node.nodeId,
        direction,
        arguments: args,
      }),
    );

  const handleUpdateDefinition = (node: UANode, fields: DataTypeField[]) =>
    runEdit(() => applyEdit({ type: 'updateDataTypeDefinition', nodeId: node.nodeId, fields }));

  const handleDuplicate = (node: UANode) =>
    runEdit(() => applyEdit({ type: 'duplicateNode', nodeId: node.nodeId }));

  const handleMove = (node: UANode, { parent, referenceType }: NewParent) =>
    runEdit(() =>
      applyEdit({
        type: 'moveNode',
        nodeId: node.nodeId,
        parent: { nodeId: parent, referenceType },
      }),
    );

  const handleChangeNodeId = (node: UANode, newNodeId: string) =>
    runEdit(() => applyEdit({ type: 'changeNodeId', nodeId: node.nodeId, newNodeId }));

  /** 番号が変わるので、選択は最初のノード（編集で注目するノード）だけにする */
  const handleRenumber = (selection: UANode[], first: string) =>
    runEdit(() => applyEdit({ type: 'renumberNodes', nodeIds: nodeIds(selection), first }));

  const handleDuplicateNodes = (selection: UANode[]) =>
    runEdit(() => applyEdit({ type: 'duplicateNodes', nodeIds: nodeIds(selection) }), true);

  const handleMoveNodes = (selection: UANode[], { parent, referenceType }: NewParent) =>
    runEdit(
      () =>
        applyEdit({
          type: 'moveNodes',
          nodeIds: nodeIds(selection),
          parent: { nodeId: parent, referenceType },
        }),
      true,
    );

  const handleDeleteNodes = (selection: UANode[]) =>
    runEdit(
      async () =>
        (await confirm(t.deleteNodesDialog(selection.length)))
          ? applyEdit({ type: 'deleteNodes', nodeIds: nodeIds(selection) })
          : null,
      true,
    );

  const handleDeleteReference = (node: UANode, reference: Reference) =>
    runEdit(() => applyEdit({ type: 'deleteReference', nodeId: node.nodeId, ...reference }));

  const handleDelete = (node: UANode) =>
    runEdit(async () =>
      (await confirm(t.deleteDialog(nodeLabel(node))))
        ? applyEdit({ type: 'deleteNode', nodeId: node.nodeId })
        : null,
    );

  const selection = multiSelection ?? (selectedNode ? [selectedNode] : []);
  const pasteParent = multiSelection ? null : selectedNode;

  /** 選んだノードを子孫ごとコピーする */
  const handleCopy = async (nodesToCopy: UANode[]) => {
    try {
      const count = await copyNodes(nodeIds(nodesToCopy));
      setCopiedCount(count);
      setError(null);
      setStatus((m) => m.nodesCopied(count));
    } catch (err) {
      showError(err);
    }
  };

  /** コピーしたノードを `parent` の下（null なら最上位）に貼り付ける */
  const handlePaste = (parent: UANode | null) =>
    runEdit(async () => {
      const next = await pasteNodes(parent?.nodeId ?? null);
      setStatus((m) => m.nodesPasted(copiedCount));
      return next;
    });

  /** ツリーでドラッグしたノードを、落とした先のノードの下へ移す */
  const handleDropNodes = (indexes: number[], parentIndex: number) =>
    runEdit(
      () =>
        applyEdit({
          type: 'moveNodesInto',
          nodeIds: indexes.map((index) => nodes[index].nodeId),
          parent: nodes[parentIndex].nodeId,
        }),
      true,
    );

  /**
   * メニューとキーボードショートカットから実行する操作（今はできないものは null）。
   * イベントのハンドラは一度だけ登録し、最新の選択と状態の操作をここから読む
   */
  const currentActions: Record<MenuAction, (() => void) | null> = {
    new: () => void handleNew(),
    open: () => void handleOpen(),
    save: canSave ? () => void handleSave(false) : null,
    saveAs: canSaveAs ? () => void handleSave(true) : null,
    importNodes: view ? () => setImportDialog({}) : null,
    exportNodes: view ? () => setExportDialog({}) : null,
    addFromCsv: view ? () => void handleChooseCsv() : null,
    compare: view ? () => void handleCompare() : null,
    undo: canUndo ? () => void handleUndo() : null,
    redo: canRedo ? () => void handleRedo() : null,
    copyNodes: selection.length > 0 ? () => void handleCopy(selection) : null,
    pasteNodes: copiedCount > 0 && view ? () => void handlePaste(pasteParent) : null,
    duplicate: multiSelection
      ? () => void handleDuplicateNodes(multiSelection)
      : selectedNode
        ? () => void handleDuplicate(selectedNode)
        : null,
    remove: multiSelection
      ? () => void handleDeleteNodes(multiSelection)
      : selectedNode
        ? () => void handleDelete(selectedNode)
        : null,
    search: view
      ? () => document.querySelector<HTMLInputElement>('.node-search input')?.focus()
      : null,
    modelInfo: view ? () => setModelDialog({}) : null,
    referenceNodeSets: view ? () => setReferenceDialog({}) : null,
    cloudLibrary: view ? () => void handleOpenCloudLibrary() : null,
    validationOptions: () => void handleOpenValidationOptions(),
    exportNodeIds: view ? () => void handleExportNodeIds() : null,
    assignNodeIds: view ? () => void handleChooseNodeIdCsv() : null,
    help: () => setHelpOpen(true),
    openSample: () => void handleOpenSample(),
    openModelDesign: () => void handleOpenModelDesign(),
    clearRecent: recentFiles.length > 0 ? () => void handleClearRecent() : null,
  };
  const actions = useRef(currentActions);
  actions.current = currentActions;
  const menuEnabled = Object.fromEntries(
    MENU_ACTIONS.map((action) => [action, currentActions[action] !== null]),
  ) as Record<MenuAction, boolean>;
  /** 入力欄にフォーカスがあるか。あれば macOS のメニューの取り消し・やり直し（⌘Z・⇧⌘Z）はその文字に使う */
  const [typing, setTyping] = useState(false);
  useEffect(() => {
    const update = () => setTyping(isTextInput(document.activeElement));
    document.addEventListener('focusin', update);
    document.addEventListener('focusout', update);
    return () => {
      document.removeEventListener('focusin', update);
      document.removeEventListener('focusout', update);
    };
  }, []);
  /** 使える操作（変わったときだけ macOS のメニューバーに知らせる） */
  const enabledKey = MENU_ACTIONS.filter(
    (action) => menuEnabled[action] || (typing && (action === 'undo' || action === 'redo')),
  ).join(',');
  useEffect(() => {
    const usable = new Set(enabledKey.split(','));
    const enabled = Object.fromEntries(MENU_ACTIONS.map((action) => [action, usable.has(action)]));
    // Tauri 外（ブラウザでの表示確認など）では知らせる先が無いが、画面の表示には影響しない
    setMenuState(enabled).catch(() => {});
  }, [enabledKey]);

  /** メニューで選ばれた操作を実行する。入力欄の中での取り消し・やり直しは、その入力欄の文字に対して行う */
  const runMenuAction = useCallback((action: MenuAction) => {
    if ((action === 'undo' || action === 'redo') && isTextInput(document.activeElement)) {
      document.execCommand(action);
      return;
    }
    actions.current[action]?.();
  }, []);
  useEffect(() => listenWhileMounted(onMenuAction(runMenuAction)), [runMenuAction]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const action = shortcutAction(event);
      if (action === null) {
        return;
      }
      const run = actions.current[action];
      // 保存・取り消し・やり直し・複製・検索はできなくてもブラウザ標準の動作をさせない
      if (run || ['save', 'saveAs', 'undo', 'redo', 'duplicate', 'search'].includes(action)) {
        event.preventDefault();
      }
      run?.();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  return (
    <div className="app">
      <header className="toolbar">
        <MenuBar
          enabled={menuEnabled}
          titles={{
            copyNodes: t.copyTitle,
            pasteNodes: pasteParent ? t.pasteUnder(nodeLabel(pasteParent)) : t.pasteAtTopLevel,
          }}
          recentFiles={recentFiles}
          onAction={runMenuAction}
          onOpenRecent={(path) => void handleOpenRecent(path)}
        />
        {file && (
          <span
            className="file-name"
            data-testid="file-name"
            title={file.path ?? fileLabel ?? undefined}
          >
            <span className="file-name-text">{fileLabel}</span>
            {canSave && (
              <span
                className="dirty-indicator"
                role="img"
                aria-label={t.unsavedChanges}
                title={t.unsavedChanges}
              >
                ●
              </span>
            )}
          </span>
        )}
      </header>

      {error && (
        <div role="alert" className="error-banner">
          {error(t)}
        </div>
      )}

      {view && view.references.missingModels.length > 0 && (
        <div role="status" className="notice-banner">
          {t.missingModelsNotice(view.references.missingModels.length)}
          <button type="button" onClick={() => setReferenceDialog({})}>
            {t.checkReferenceNodeSets}
          </button>
        </div>
      )}

      {file && view ? (
        <main className="workspace">
          <nav className="tree-pane">
            <div role="tablist" className="tabs" aria-label={t.treeViews}>
              {(
                [
                  ['nodes', t.nodesTab],
                  ['types', t.typesTab],
                ] as const
              ).map(([tab, label]) => (
                <button
                  key={tab}
                  type="button"
                  role="tab"
                  aria-selected={treeTab === tab}
                  onClick={() => setTreeTab(tab)}
                >
                  {label}
                </button>
              ))}
            </div>
            <div
              role="tabpanel"
              aria-label={t.nodesTab}
              className="tree-tabpanel"
              hidden={treeTab !== 'nodes'}
            >
              <NodeTree
                key={file.revision}
                nodes={nodes}
                tree={view.overview.tree}
                selectedIndex={selectedNode ? selectedIndex : null}
                selectedIndexes={selectedIndexes}
                onSelect={(index) => setSelectedNodeId(nodes[index].nodeId)}
                onSelectMany={(indexes) =>
                  setSelectedNodeIds(indexes.map((index) => nodes[index].nodeId))
                }
                onDropNodes={handleDropNodes}
              />
              <AddTopLevelNodeForm
                key={`top:${viewVersion}`}
                namespacePrefix={view.overview.namespaceUris.length > 0 ? '1:' : ''}
                types={knownNodes}
                onAdd={handleAddTopLevel}
              />
            </div>
            {treeTab === 'types' && (
              <div role="tabpanel" aria-label={t.typesTab} className="tree-tabpanel types-panel">
                <TypeHierarchyView
                  result={
                    hierarchy === null
                      ? null
                      : 'value' in hierarchy
                        ? { items: hierarchy.value }
                        : { error: hierarchy.error(t) }
                  }
                  selectedNodeId={selectedNode?.nodeId ?? null}
                  viewedNodeId={viewedTypeId}
                  includeReferences={includeReferenceTypes}
                  onIncludeReferences={setIncludeReferenceTypes}
                  onSelect={setSelectedNodeId}
                  onView={(nodeId) => setViewedType({ nodeId, selection: selectionKey })}
                />
              </div>
            )}
          </nav>
          <section className="details-pane">
            {viewedTypeId !== null ? (
              <TypeDetailsPanel
                result={
                  typeDetails === null
                    ? null
                    : 'value' in typeDetails
                      ? { details: typeDetails.value }
                      : { error: typeDetails.error(t) }
                }
                onClose={() => setViewedType(null)}
              />
            ) : multiSelection ? (
              <MultiNodeActions
                nodes={multiSelection}
                parentCandidates={nodes}
                onDuplicate={() => handleDuplicateNodes(multiSelection)}
                onMove={(parent) => handleMoveNodes(multiSelection, parent)}
                onRenumber={(first) => handleRenumber(multiSelection, first)}
                onDelete={() => handleDeleteNodes(multiSelection)}
              />
            ) : selectedNode ? (
              <>
                <div role="tablist" className="tabs" aria-label={t.nodeViews}>
                  {(
                    [
                      ['attributes', t.attributesTab],
                      ['graph', t.graphTab],
                    ] as const
                  ).map(([tab, label]) => (
                    <button
                      key={tab}
                      type="button"
                      role="tab"
                      aria-selected={detailsTab === tab}
                      onClick={() => setDetailsTab(tab)}
                    >
                      {label}
                    </button>
                  ))}
                </div>
                {detailsTab === 'attributes' ? (
                  <div role="tabpanel" aria-label={t.attributesTab}>
                    <NodeDetails
                      node={selectedNode}
                      onDeleteReference={(reference) =>
                        handleDeleteReference(selectedNode, reference)
                      }
                      value={selectedValue}
                      knownNodes={knownNodes}
                    />
                    {inheritedTypeId !== null && (
                      <InheritedMembers
                        result={
                          inherited === null
                            ? null
                            : 'value' in inherited
                              ? { members: inherited.value }
                              : { error: inherited.error(t) }
                        }
                        onSelect={setSelectedNodeId}
                      />
                    )}
                    {instanceId !== null && (
                      <TypeMembersForm
                        key={`members:${instanceId}:${viewVersion}`}
                        result={
                          typeMembers === null
                            ? null
                            : 'value' in typeMembers
                              ? { members: typeMembers.value }
                              : { error: typeMembers.error(t) }
                        }
                        onAdd={(members) => handleAddTypeMembers(selectedNode, members)}
                      />
                    )}
                    {selectedDeclaration && (
                      <ModellingRuleForm
                        key={`rule:${selectedNode.nodeId}:${viewVersion}`}
                        rule={selectedDeclaration.modellingRule ?? null}
                        onUpdate={(rule) => handleSetModellingRule(selectedNode, rule)}
                      />
                    )}
                    <TypeAttributesForm
                      key={`type:${selectedNode.nodeId}:${viewVersion}`}
                      node={selectedNode}
                      onUpdate={(update) => handleUpdateTypeAttributes(selectedNode, update)}
                    />
                    {selectedNode.nodeClass === 'Object' && (
                      <EventNotifierForm
                        key={`notifier:${selectedNode.nodeId}:${viewVersion}`}
                        eventNotifier={selectedNode.eventNotifier}
                        onUpdate={(value) => handleSetEventNotifier(selectedNode, value)}
                      />
                    )}
                    {selectedNode.nodeClass === 'Method' && (
                      <ExecutableForm
                        key={`executable:${selectedNode.nodeId}:${viewVersion}`}
                        executable={selectedNode.executable}
                        onUpdate={(value) => handleSetExecutable(selectedNode, value)}
                      />
                    )}
                    <SupertypeForm
                      key={`supertype:${selectedNode.nodeId}:${viewVersion}`}
                      node={selectedNode}
                      types={knownNodes}
                      onChange={(supertype) => handleChangeSupertype(selectedNode, supertype)}
                    />
                    {selectedStateMachine && (
                      <StateMachineForm
                        key={`machine:${selectedNode.nodeId}:${viewVersion}`}
                        machine={selectedStateMachine}
                        namespacePrefix={namespacePrefix(selectedNode.browseName)}
                        onAddState={(state) => handleAddState(selectedNode, state)}
                        onAddTransition={(transition) =>
                          handleAddTransition(selectedNode, transition)
                        }
                        onSelect={setSelectedNodeId}
                      />
                    )}
                    <NodeMetadataForm
                      key={`metadata:${selectedNode.nodeId}:${viewVersion}`}
                      node={selectedNode}
                      onUpdate={(metadata) => handleUpdateMetadata(selectedNode, metadata)}
                    />
                    <AccessForm
                      key={`access:${selectedNode.nodeId}:${viewVersion}`}
                      node={selectedNode}
                      onUpdate={(access) => handleUpdateAccess(selectedNode, access)}
                    />
                    <DesignNotesForm
                      key={`notes:${selectedNode.nodeId}:${viewVersion}`}
                      notes={view?.overview.designNotes[selectedIndex] ?? null}
                      onUpdate={(notes) => handleSetDesignNotes(selectedNode, notes)}
                    />
                    {selectedAnalog && (
                      <AnalogPropertiesForm
                        key={`analog:${selectedNode.nodeId}:${viewVersion}`}
                        view={selectedAnalog}
                        units={units && 'value' in units ? units.value : []}
                        onUpdate={(update) => handleUpdateAnalog(selectedNode, update)}
                      />
                    )}
                    {(selectedNode.nodeClass === 'Variable' ||
                      selectedNode.nodeClass === 'VariableType') && (
                      <VariableAttributesForm
                        key={`variable:${selectedNode.nodeId}:${viewVersion}`}
                        node={selectedNode}
                        value={selectedValue}
                        dataTypes={dataTypes}
                        onUpdate={(update) => handleUpdateVariable(selectedNode, update)}
                      />
                    )}
                    {selectedNode.nodeClass === 'Method' &&
                      selectedArguments &&
                      (['input', 'output'] as const).map((direction) => (
                        <MethodArgumentsForm
                          key={`arguments:${direction}:${selectedNode.nodeId}:${viewVersion}`}
                          direction={direction}
                          arguments={selectedArguments[direction]}
                          dataTypes={dataTypes}
                          onUpdate={(args) => handleUpdateArguments(selectedNode, direction, args)}
                        />
                      ))}
                    {selectedNode.nodeClass === 'DataType' && selectedDefinitionKind && (
                      <DataTypeDefinitionForm
                        key={`definition:${selectedNode.nodeId}:${viewVersion}`}
                        kind={selectedDefinitionKind}
                        fields={selectedNode.definition?.fields}
                        dataTypes={dataTypes}
                        onUpdate={(fields) => handleUpdateDefinition(selectedNode, fields)}
                      />
                    )}
                    <AddReferenceForm
                      key={`reference:${selectedNode.nodeId}:${viewVersion}`}
                      node={selectedNode}
                      nodes={knownNodes}
                      onAdd={(reference) => handleAddReference(selectedNode, reference)}
                    />
                    <NodeActions
                      key={`${selectedNode.nodeId}:${viewVersion}`}
                      node={selectedNode}
                      types={knownNodes}
                      onUpdate={(update) => handleUpdate(selectedNode, update)}
                      onAddChild={(child) => handleAddChild(selectedNode, child)}
                      onDelete={() => handleDelete(selectedNode)}
                      parentCandidates={nodes}
                      onDuplicate={() => handleDuplicate(selectedNode)}
                      onMove={(parent) => handleMove(selectedNode, parent)}
                      onChangeNodeId={(newNodeId) => handleChangeNodeId(selectedNode, newNodeId)}
                      onRenumber={(first) => handleRenumber([selectedNode], first)}
                    />
                  </div>
                ) : (
                  <div role="tabpanel" aria-label={t.graphTab} className="graph-panel">
                    {graphResult?.key !== graphKey ? (
                      <p className="placeholder">{t.loadingGraph}</p>
                    ) : graphResult.graph ? (
                      <ReferenceGraphView
                        graph={graphResult.graph}
                        onSelectNode={setSelectedNodeId}
                      />
                    ) : (
                      <p className="error-text">
                        {t.failedToLoadGraph(graphResult.error?.(t) ?? '')}
                      </p>
                    )}
                  </div>
                )}
              </>
            ) : (
              <NodeDetails node={null} />
            )}
          </section>
        </main>
      ) : (
        <main className="empty-state">
          <div className="empty-state-content">
            <p>{t.emptyState}</p>
            <div className="empty-state-actions">
              <button type="button" onClick={handleOpenSample}>
                {t.openSample}
              </button>
              <button type="button" onClick={() => setHelpOpen(true)}>
                {t.help}
              </button>
            </div>
          </div>
        </main>
      )}

      {issues.length > 0 && (
        <section className="issues-pane" aria-label={t.validationIssues(issues.length)}>
          <h2>{t.validationIssues(issues.length)}</h2>
          <ul>
            {issues.map((issue, i) => (
              <li key={i}>
                <span className={`severity severity-${issue.severity}`}>
                  {t.severities[issue.severity]}
                </span>
                <button
                  type="button"
                  className="issue-link"
                  onClick={() => setSelectedNodeId(issue.nodeId)}
                >
                  {t.issue(issue)}
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}

      {comparison && view && (
        <ComparisonPane
          key={comparison.path}
          comparison={comparison.result}
          onSelect={setSelectedNodeId}
          onCompareAgain={() => compareWith(comparison.path)}
          onClose={() => setComparison(null)}
        />
      )}

      <footer className="status-bar">
        <span className="status" data-testid="status-text" aria-live="polite" title={status(t)}>
          {status(t)}
        </span>
        {file && (
          <span className="file-path" data-testid="file-path" title={file.path ?? undefined}>
            {file.path ?? t.notSavedYet}
          </span>
        )}
        <select
          className="language-select"
          aria-label={t.language}
          value={language}
          onChange={(event) => setLanguage(event.target.value as Language)}
        >
          {LANGUAGES.map(({ code, label }) => (
            <option key={code} value={code}>
              {label}
            </option>
          ))}
        </select>
      </footer>

      {modelDialog && view && (
        <ModelInfoDialog
          namespaceUris={view.overview.namespaceUris}
          models={view.overview.models}
          error={modelDialog.error?.(t)}
          onApply={handleUpdateModelInfo}
          onCancel={() => setModelDialog(null)}
          onAddNamespaceMetadata={handleAddNamespaceMetadata}
        />
      )}

      {referenceDialog && view && (
        <ReferenceNodeSetsDialog
          nodesets={view.references.nodesets}
          missingModels={view.references.missingModels}
          error={referenceDialog.error?.(t)}
          onLoad={handleLoadReference}
          onRemove={handleRemoveReference}
          onClose={() => setReferenceDialog(null)}
        />
      )}

      {cloudDialog && view && (
        <CloudLibraryDialog
          hasApiKey={cloudDialog.hasApiKey}
          results={cloudDialog.results}
          canLoadMore={cloudDialog.canLoadMore}
          busy={cloudDialog.busy}
          error={cloudDialog.error?.(t)}
          onSaveApiKey={(key) => void handleSaveCloudApiKey(key)}
          onSearch={(query) => void handleSearchCloud(query)}
          onLoadMore={() =>
            void handleLoadMoreCloud(cloudDialog.query, cloudDialog.results ?? [])
          }
          onUseAsReference={(nodeset) => void handleUseCloudAsReference(nodeset)}
          onImportFrom={(nodeset) => void handleImportFromCloud(nodeset)}
          onClose={() => setCloudDialog(null)}
        />
      )}

      {validationDialog && (
        <ValidationOptionsDialog
          options={validationDialog.options}
          error={validationDialog.error?.(t)}
          onApply={(options) => void handleApplyValidationOptions(options)}
          onClose={() => setValidationDialog(null)}
        />
      )}

      {importDialog && view && (
        <ImportNodesDialog
          source={importSource}
          parentCandidates={view.overview.nodes}
          error={importDialog.error?.(t)}
          onPickSource={handlePickImportSource}
          onImport={handleImport}
          onClose={() => setImportDialog(null)}
        />
      )}

      {csvDialog && view && (
        <CsvNodesDialog
          fileName={baseName(csvDialog.path)}
          rows={csvDialog.rows}
          error={csvDialog.error?.(t)}
          onPick={handleChooseCsv}
          onAdd={() => handleAddCsv(csvDialog.path, csvDialog.rows)}
          onClose={() => setCsvDialog(null)}
        />
      )}

      {nodeIdDialog && view && (
        <NodeIdAssignmentDialog
          fileName={baseName(nodeIdDialog.path)}
          plan={nodeIdDialog.plan}
          error={nodeIdDialog.error?.(t)}
          onPick={handleChooseNodeIdCsv}
          onAssign={() => handleAssignNodeIds(nodeIdDialog.path, nodeIdDialog.plan)}
          onClose={() => setNodeIdDialog(null)}
        />
      )}

      {helpOpen && (
        <HelpDialog onOpenSample={handleOpenSample} onClose={() => setHelpOpen(false)} />
      )}

      {exportDialog && view && (
        <ExportDialog
          selectedCount={selectedNodeIds.length}
          releaseCounts={releaseCountsOf(view.overview.nodes)}
          error={exportDialog.error?.(t)}
          onExport={handleExport}
          onClose={() => setExportDialog(null)}
        />
      )}

      {newDialog && (
        <NewNodeSetDialog
          error={newDialog.error?.(t)}
          onCreate={handleCreate}
          onCancel={() => setNewDialog(null)}
        />
      )}
    </div>
  );
}

export default App;
