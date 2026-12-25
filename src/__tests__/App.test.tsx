import { act, render, screen, fireEvent, waitFor, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { I18nProvider, LANGUAGE_STORAGE_KEY } from '../i18n/I18nProvider';
import { describe, it, expect, vi, beforeEach } from 'vitest';
import App from '../App';
import {
  addCsvNodes,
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
  importNodes,
  loadReferenceNodeSet,
  onCloseRequested,
  onMenuAction,
  openImportSource,
  openNodeSet,
  openSampleNodeSet,
  openModelDesign,
  pickModelDesignFile,
  pasteNodes,
  previewCsvNodes,
  pickCsvFile,
  pickExportPath,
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
  getRecentFiles,
  clearRecentFiles,
  onOpenRecent,
  getValidationOptions,
  setValidationOptions,
  openNetworkWindow,
  hasCloudApiKey,
  setCloudApiKey,
  searchCloudLibrary,
  downloadCloudNodeSet,
  exportNodeIdCsv,
  previewNodeIdAssignment,
  assignNodeIds,
} from '../services/tauriClient';
import { messages } from '../i18n/messages';
import { sampleGraph, sampleOverview, sampleView } from './fixtures';
import { boilerType, DI_URI, diReferences } from './typeFixtures';
import { VALIDATION_RULES, type EditorView, type ReferenceGraph, type UANode } from '../types/nodeset';

vi.mock('../services/tauriClient', async (importOriginal) => ({
  MENU_ACTIONS: (await importOriginal<typeof import('../services/tauriClient')>()).MENU_ACTIONS,
  setMenuState: vi.fn(),
  openNodeSet: vi.fn(),
  createNodeSet: vi.fn(),
  pickNodeSetFile: vi.fn(),
  applyEdit: vi.fn(),
  undo: vi.fn(),
  redo: vi.fn(),
  confirm: vi.fn(),
  setMenuLanguage: vi.fn(),
  getReferenceGraph: vi.fn(),
  getInheritedMembers: vi.fn(),
  getAvailableMembers: vi.fn(),
  getTypeHierarchy: vi.fn(),
  getTypeDetails: vi.fn(),
  getUnits: vi.fn(),
  saveNodeSet: vi.fn(),
  saveNodeSetAs: vi.fn(),
  pickSavePath: vi.fn(),
  onCloseRequested: vi.fn(),
  loadReferenceNodeSet: vi.fn(),
  removeReferenceNodeSet: vi.fn(),
  restoreReferenceNodeSets: vi.fn(),
  openImportSource: vi.fn(),
  importNodes: vi.fn(),
  exportNodesTable: vi.fn(),
  pickExportPath: vi.fn(),
  pickCsvFile: vi.fn(),
  previewCsvNodes: vi.fn(),
  addCsvNodes: vi.fn(),
  compareNodeSet: vi.fn(),
  copyNodes: vi.fn(),
  pasteNodes: vi.fn(),
  onMenuAction: vi.fn(),
  openSampleNodeSet: vi.fn(),
  openModelDesign: vi.fn(),
  pickModelDesignFile: vi.fn(),
  getRecentFiles: vi.fn(),
  clearRecentFiles: vi.fn(),
  onOpenRecent: vi.fn(),
  getValidationOptions: vi.fn(),
  openNetworkWindow: vi.fn(),
  setValidationOptions: vi.fn(),
  hasCloudApiKey: vi.fn(),
  setCloudApiKey: vi.fn(),
  searchCloudLibrary: vi.fn(),
  downloadCloudNodeSet: vi.fn(),
  exportNodeIdCsv: vi.fn(),
  previewNodeIdAssignment: vi.fn(),
  assignNodeIds: vi.fn(),
}));

vi.mock('../components/ReferenceGraphView', () => ({
  ReferenceGraphView: ({
    graph,
    onSelectNode,
  }: {
    graph: ReferenceGraph;
    onSelectNode: (nodeId: string) => void;
  }) => (
    <div data-testid="graph">
      {graph.nodes.map((node) => (
        <button key={node.nodeId} type="button" onClick={() => onSelectNode(node.nodeId)}>
          {`Graph ${node.label}`}
        </button>
      ))}
    </div>
  ),
}));

const pickMock = vi.mocked(pickNodeSetFile);
const openMock = vi.mocked(openNodeSet);
const createMock = vi.mocked(createNodeSet);
const applyMock = vi.mocked(applyEdit);
const undoMock = vi.mocked(undo);
const redoMock = vi.mocked(redo);
const confirmMock = vi.mocked(confirm);
const menuLanguageMock = vi.mocked(setMenuLanguage);
const graphMock = vi.mocked(getReferenceGraph);
const inheritedMock = vi.mocked(getInheritedMembers);
const availableMembersMock = vi.mocked(getAvailableMembers);
const hierarchyMock = vi.mocked(getTypeHierarchy);
const typeDetailsMock = vi.mocked(getTypeDetails);
const unitsMock = vi.mocked(getUnits);
const saveMock = vi.mocked(saveNodeSet);
const saveAsMock = vi.mocked(saveNodeSetAs);
const pickSaveMock = vi.mocked(pickSavePath);
const onCloseMock = vi.mocked(onCloseRequested);
const loadReferenceMock = vi.mocked(loadReferenceNodeSet);
const removeReferenceMock = vi.mocked(removeReferenceNodeSet);
const restoreMock = vi.mocked(restoreReferenceNodeSets);
const openImportMock = vi.mocked(openImportSource);
const importMock = vi.mocked(importNodes);
const exportMock = vi.mocked(exportNodesTable);
const pickExportMock = vi.mocked(pickExportPath);
const pickCsvMock = vi.mocked(pickCsvFile);
const previewCsvMock = vi.mocked(previewCsvNodes);
const addCsvMock = vi.mocked(addCsvNodes);
const compareMock = vi.mocked(compareNodeSet);
const copyMock = vi.mocked(copyNodes);
const pasteMock = vi.mocked(pasteNodes);
const menuActionMock = vi.mocked(onMenuAction);
const menuStateMock = vi.mocked(setMenuState);
const openSampleMock = vi.mocked(openSampleNodeSet);
const openModelDesignMock = vi.mocked(openModelDesign);
const pickModelDesignMock = vi.mocked(pickModelDesignFile);
const recentMock = vi.mocked(getRecentFiles);
const clearRecentMock = vi.mocked(clearRecentFiles);
const openRecentMock = vi.mocked(onOpenRecent);
const getValidationMock = vi.mocked(getValidationOptions);
const openNetworkMock = vi.mocked(openNetworkWindow);
const setValidationMock = vi.mocked(setValidationOptions);
const hasCloudKeyMock = vi.mocked(hasCloudApiKey);
const setCloudKeyMock = vi.mocked(setCloudApiKey);
const searchCloudMock = vi.mocked(searchCloudLibrary);
const downloadCloudMock = vi.mocked(downloadCloudNodeSet);
const exportNodeIdsMock = vi.mocked(exportNodeIdCsv);
const previewNodeIdsMock = vi.mocked(previewNodeIdAssignment);
const assignNodeIdsMock = vi.mocked(assignNodeIds);
const unlistenMenu = vi.fn();
const unlistenClose = vi.fn();

/** App が登録したウィンドウクローズ要求のハンドラ */
function closeHandler(): () => Promise<boolean> {
  expect(onCloseMock).toHaveBeenCalledTimes(1);
  return onCloseMock.mock.calls[0][0];
}

/** ファイルを開き、属性を編集して未保存の状態にする */
/** 開いたままのファイルを編集して未保存の状態にする */
async function openAndEditAgain() {
  applyMock.mockResolvedValueOnce({
    ...sampleView,
    canUndo: true,
    dirty: true,
  });
  select('SampleDevice');
  fireEvent.click(applyAttributesButton());
  await screen.findByLabelText('Unsaved changes');
}

async function openAndEdit(opened: EditorView = sampleView) {
  await openFile('/models/model.xml', opened);
  applyMock.mockResolvedValueOnce({ ...opened, canUndo: true, dirty: true });
  select('SampleDevice');
  fireEvent.click(applyAttributesButton());
  await screen.findByLabelText('Unsaved changes');
}

function viewWith(nodes: UANode[], extra: Partial<EditorView> = {}): EditorView {
  return { ...sampleView, overview: { ...sampleOverview, nodes }, ...extra };
}

/** sampleOverview から最後のノード（Reset, index 3）を削除した状態 */
function viewWithoutReset(extra: Partial<EditorView> = {}): EditorView {
  return {
    ...sampleView,
    overview: {
      ...sampleOverview,
      nodes: sampleOverview.nodes.slice(0, 3),
      tree: sampleOverview.tree.slice(0, 1),
    },
    ...extra,
  };
}

async function openFile(path = '/models/model.xml', view: EditorView = sampleView) {
  pickMock.mockResolvedValueOnce(path);
  openMock.mockResolvedValueOnce(view);
  fireEvent.click(menuItem('Open NodeSet…'));
  await screen.findByRole('tree', { name: 'Nodes' });
}

/** 空の NodeSet（新規作成直後の Rust 出力相当） */
const emptyView: EditorView = {
  ...sampleView,
  overview: {
    namespaceUris: ['urn:example:boiler'],
    models: [{ modelUri: 'urn:example:boiler', version: '1.0.0' }],
    nodes: [],
    tree: [],
    issues: [],
    values: [],
    methodArguments: [],
    definitionKinds: [],
    instanceDeclarations: [],
    analogItems: [],
    designNotes: [],
    stateMachines: [],
  },
};

async function createNew(uri = 'urn:example:boiler', view: EditorView = emptyView) {
  createMock.mockResolvedValueOnce(view);
  fireEvent.click(menuItem('New…'));
  const dialog = screen.getByRole('dialog', { name: 'New NodeSet' });
  fireEvent.change(within(dialog).getByLabelText('Namespace URI'), {
    target: { value: uri },
  });
  fireEvent.click(within(dialog).getByRole('button', { name: 'Create' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
}

/** ツリー欄のフォームで最上位ノードを追加する */
function addTopLevel(browseName: string) {
  const form = screen.getByRole('form', { name: 'Add node' });
  fireEvent.change(within(form).getByLabelText('BrowseName'), {
    target: { value: browseName },
  });
  fireEvent.click(within(form).getByRole('button', { name: 'Add node' }));
}

function select(name: string) {
  fireEvent.click(screen.getByRole('button', { name: `Select ${name}` }));
}

/** 「属性の編集」フォームの適用ボタン（ほかのフォームにも適用ボタンがある） */
function applyAttributesButton() {
  return within(screen.getByRole('form', { name: 'Edit attributes' })).getByRole('button', {
    name: 'Apply',
  });
}

function detailsHeading() {
  return screen.getByRole('heading', { level: 2 });
}

/** メニューの項目がどのメニューにあるか */
const MENU_OF: Record<string, string> = {
  'New…': 'File',
  'Open NodeSet…': 'File',
  Save: 'File',
  'Save As…': 'File',
  'Import nodes…': 'File',
  'Export…': 'File',
  'Add from CSV…': 'File',
  'Open ModelDesign…': 'File',
  'Compare…': 'File',
  Undo: 'Edit',
  Redo: 'Edit',
  'Copy Nodes': 'Edit',
  'Paste Nodes': 'Edit',
  'Duplicate Nodes': 'Edit',
  'Delete Nodes': 'Edit',
  'Find Nodes': 'Edit',
  'Model info…': 'Model',
  'Reference NodeSets…': 'Model',
  'Validation settings…': 'Model',
  'Open Network View': 'Model',
  'Search UA Cloud Library…': 'Model',
  'Export NodeId CSV…': 'Model',
  'Assign NodeIds from CSV…': 'Model',
  'NodeWeaver Help': 'Help',
  'Open Sample NodeSet': 'Help',
  '新規作成…': 'ファイル',
  'NodeSet を開く…': 'ファイル',
  '保存': 'ファイル',
  '別名で保存…': 'ファイル',
  '取り込み…': 'ファイル',
  '書き出し…': 'ファイル',
  'CSV から追加…': 'ファイル',
  '比較…': 'ファイル',
  '取り消す': '編集',
  'やり直す': '編集',
  'モデル情報…': 'モデル',
  '参照 NodeSet…': 'モデル',
};

/** 開いているメニューの項目の名前（区切り線は除く） */
function itemsIn(menu: HTMLElement) {
  return within(menu)
    .getAllByRole('menuitem')
    .map((item) => item.textContent);
}

/** 最後に macOS のメニューバーに知らせた、使える操作 */
const lastMenuStateOf = () => menuStateMock.mock.lastCall?.[0] ?? {};

/** ウインドウ内のメニューバーの項目（そのメニューが開いていなければ開く） */
function menuItem(name: string): HTMLElement {
  const shown = screen.queryByRole('menuitem', { name });
  if (shown) {
    return shown;
  }
  fireEvent.click(within(screen.getByRole('menubar')).getByRole('menuitem', { name: MENU_OF[name] }));
  return screen.getByRole('menuitem', { name });
}

describe('App', () => {
  beforeEach(() => {
    vi.resetAllMocks();
    onCloseMock.mockResolvedValue(unlistenClose);
    menuActionMock.mockResolvedValue(unlistenMenu);
    menuLanguageMock.mockResolvedValue(undefined);
    menuStateMock.mockResolvedValue(undefined);
    restoreMock.mockResolvedValue({ loaded: [], failed: [] });
    recentMock.mockResolvedValue([]);
    clearRecentMock.mockResolvedValue(undefined);
    openRecentMock.mockResolvedValue(vi.fn());
    inheritedMock.mockResolvedValue([]);
    availableMembersMock.mockResolvedValue([]);
    hierarchyMock.mockResolvedValue([]);
    unitsMock.mockResolvedValue([]);
  });

  it('renders the empty state without repeating the app name of the title bar', () => {
    renderInEnglish(<App />);
    expect(screen.queryByRole('heading', { name: 'NodeWeaver' })).toBeNull();
    expect(screen.getByText('Open a NodeSet2.xml file to get started')).toBeInTheDocument();
    expect(screen.getByTestId('status-text')).toHaveTextContent('Ready');
    expect(menuItem('Undo')).toBeDisabled();
    expect(menuItem('Redo')).toBeDisabled();
  });

  describe('status bar', () => {
    it('shows the status and the path of the open file below the workspace', async () => {
      renderInEnglish(<App />);
      const statusBar = screen.getByRole('contentinfo');
      expect(within(statusBar).getByTestId('status-text')).toHaveTextContent('Ready');
      expect(within(screen.getByRole('banner')).queryByTestId('status-text')).toBeNull();
      // 言語の選択もツールバーの幅を使わないよう、ステータスバーに置く
      expect(within(statusBar).getByRole('combobox', { name: 'Language' })).toBeInTheDocument();

      await openFile();
      expect(within(statusBar).getByTestId('status-text')).toHaveTextContent(
        'Loaded 4 nodes from model.xml',
      );
      expect(within(statusBar).getByTestId('file-path')).toHaveTextContent('/models/model.xml');
    });

    it('says that a new NodeSet has not been saved yet', async () => {
      renderInJapanese(<App />);
      createMock.mockResolvedValueOnce(emptyView);
      fireEvent.click(menuItem('新規作成…'));
      const dialog = screen.getByRole('dialog');
      fireEvent.change(within(dialog).getByLabelText('名前空間 URI'), {
        target: { value: 'urn:example:boiler' },
      });
      fireEvent.click(within(dialog).getByRole('button', { name: '作成' }));
      const statusBar = screen.getByRole('contentinfo');
      expect(await within(statusBar).findByTestId('file-path')).toHaveTextContent('未保存');
    });
  });

  it('opens the picked file and shows its node tree', async () => {
    renderInEnglish(<App />);
    await openFile();

    expect(openMock).toHaveBeenCalledWith('/models/model.xml');
    expect(screen.getByRole('treeitem', { name: 'SampleDevice' })).toBeInTheDocument();
    expect(screen.getByTestId('status-text')).toHaveTextContent('Loaded 4 nodes from model.xml');
    expect(screen.getByText('Select a node to see its attributes')).toBeInTheDocument();
  });

  it('does nothing when the dialog is cancelled', async () => {
    pickMock.mockResolvedValueOnce(null);
    renderInEnglish(<App />);
    fireEvent.click(menuItem('Open NodeSet…'));

    await waitFor(() => expect(pickMock).toHaveBeenCalled());
    expect(openMock).not.toHaveBeenCalled();
    expect(screen.getByTestId('status-text')).toHaveTextContent('Ready');
  });

  it('shows the backend error message when opening fails', async () => {
    pickMock.mockResolvedValueOnce('/models/bad.xml');
    openMock.mockRejectedValueOnce('Root element must be UANodeSet, found Foo');
    renderInEnglish(<App />);
    fireEvent.click(menuItem('Open NodeSet…'));

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Failed to open bad.xml: Root element must be UANodeSet, found Foo',
    );
  });

  it('shows backend errors in the display language and follows language changes', async () => {
    pickMock.mockResolvedValueOnce('/models/bad.xml');
    openMock.mockRejectedValueOnce({
      code: 'unexpectedRoot',
      element: 'Foo',
      message: 'Root element must be UANodeSet, found Foo',
    });
    renderInJapanese(<App />);
    fireEvent.click(menuItem('NodeSet を開く…'));

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'bad.xml を開けませんでした: NodeSet2.xml ではありません（ルート要素が UANodeSet ではなく Foo です）',
    );
    fireEvent.change(screen.getByRole('combobox', { name: '言語' }), {
      target: { value: 'en' },
    });
    expect(screen.getByRole('alert')).toHaveTextContent(
      'Failed to open bad.xml: This is not a NodeSet2.xml file (the root element is Foo, not UANodeSet)',
    );
  });

  it('shows the full path of the open file as a tooltip on its name', async () => {
    renderInEnglish(<App />);
    const path = '/models/a-very-long-information-model-name-for-the-boiler-plant.NodeSet2.xml';
    await openFile(path);
    expect(screen.getByTestId('file-name')).toHaveAttribute('title', path);
    expect(screen.getByTestId('status-text')).toHaveAttribute(
      'title',
      'Loaded 4 nodes from a-very-long-information-model-name-for-the-boiler-plant.NodeSet2.xml',
    );
  });

  it('shows the message of an Error thrown by the client', async () => {
    pickMock.mockRejectedValueOnce(new Error('dialog unavailable'));
    renderInEnglish(<App />);
    fireEvent.click(menuItem('Open NodeSet…'));

    expect(await screen.findByRole('alert')).toHaveTextContent('dialog unavailable');
  });

  it('shows attributes and actions of the selected node', async () => {
    renderInEnglish(<App />);
    await openFile();

    select('SampleDevice');
    expect(detailsHeading()).toHaveTextContent('SampleDevice');
    expect(screen.getAllByText('ns=1;i=1001').length).toBeGreaterThan(0);
    expect(screen.getByRole('button', { name: 'Delete node' })).toBeInTheDocument();
  });

  it('lists validation issues of the opened file', async () => {
    renderInEnglish(<App />);
    await openFile('/models/dup.xml', {
      ...sampleView,
      overview: {
        ...sampleOverview,
        issues: [
          {
            kind: 'duplicateNodeId',
            nodeId: 'ns=1;i=1001',
            count: 2,
            message: 'NodeId ns=1;i=1001 is defined 2 times',
            severity: 'error',
          },
          {
            kind: 'missingTypeDefinition',
            nodeId: 'ns=1;i=1003',
            message: 'ns=1;i=1003 has no type definition',
            severity: 'warning',
          },
        ],
      },
    });

    const issues = screen.getByRole('region', {
      name: 'Validation issues (2)',
    });
    const items = within(issues).getAllByRole('listitem');
    expect(items[0]).toHaveTextContent('ErrorNodeId ns=1;i=1001 is defined 2 times');
    expect(items[1]).toHaveTextContent('Warningns=1;i=1003 has no type definition');
    expect(within(items[1]).getByText('Warning')).toHaveClass('severity', 'severity-warning');
  });

  it('chooses which checks run and their severity', async () => {
    const options = {
      rules: VALIDATION_RULES.map((rule) => ({ rule, enabled: true, severity: 'error' as const })),
    };
    renderInEnglish(<App />);
    // NodeSet を開いていなくても設定できる
    getValidationMock.mockResolvedValueOnce(options);
    setValidationMock.mockResolvedValueOnce(null);
    fireEvent.click(menuItem('Validation settings…'));
    let dialog = await screen.findByRole('dialog', { name: 'Validation settings' });
    fireEvent.click(within(dialog).getByRole('checkbox', { name: 'Run Duplicate NodeIds' }));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Apply' }));
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: 'Validation settings' })).toBeNull(),
    );
    expect(setValidationMock).toHaveBeenCalledWith({
      rules: [{ ...options.rules[0], enabled: false }, ...options.rules.slice(1)],
    });

    // 開いている NodeSet は、新しい設定で検証し直した結果を表示する
    await openFile();
    select('Temperature');
    getValidationMock.mockResolvedValueOnce(options);
    fireEvent.click(menuItem('Validation settings…'));
    dialog = await screen.findByRole('dialog', { name: 'Validation settings' });
    fireEvent.change(
      within(dialog).getByRole('combobox', { name: 'Severity of Duplicate NodeIds' }),
      { target: { value: 'warning' } },
    );
    setValidationMock.mockRejectedValueOnce({ code: 'noDocument', message: 'No document' });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Apply' }));
    expect(await within(dialog).findByRole('alert')).toBeInTheDocument();
    setValidationMock.mockResolvedValueOnce({
      ...sampleView,
      overview: {
        ...sampleOverview,
        issues: [
          {
            kind: 'duplicateNodeId',
            nodeId: 'ns=1;i=1001',
            count: 2,
            message: 'NodeId ns=1;i=1001 is defined 2 times',
            severity: 'warning',
          },
        ],
      },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Apply' }));
    expect(
      await screen.findByRole('region', { name: 'Validation issues (1)' }),
    ).toHaveTextContent('Warning');
    expect(screen.getByRole('treeitem', { name: 'Temperature' })).toHaveAttribute(
      'aria-selected',
      'true',
    );

    // 設定を読めなければステータスに出す
    getValidationMock.mockRejectedValueOnce({ code: 'noDocument', message: 'No document' });
    fireEvent.click(menuItem('Validation settings…'));
    await waitFor(() => expect(getValidationMock).toHaveBeenCalledTimes(3));
    expect(screen.queryByRole('dialog', { name: 'Validation settings' })).toBeNull();
  });

  it('selects the node of an issue when the issue is clicked', async () => {
    renderInEnglish(<App />);
    await openFile('/models/model.xml', {
      ...sampleView,
      overview: {
        ...sampleOverview,
        issues: [
          {
            kind: 'missingTypeDefinition',
            nodeId: 'ns=1;i=1003',
            message: 'ns=1;i=1003 has no type definition',
            severity: 'error',
          },
        ],
      },
    });

    fireEvent.click(screen.getByRole('button', { name: 'ns=1;i=1003 has no type definition' }));
    expect(screen.getByRole('treeitem', { name: 'Unit' })).toHaveAttribute('aria-selected', 'true');
  });

  describe('model info', () => {
    it('edits the namespaces and models in a dialog', async () => {
      renderInEnglish(<App />);
      expect(menuItem('Model info…')).toBeDisabled();
      await openFile();
      applyMock.mockResolvedValueOnce({ ...sampleView, dirty: true, canUndo: true });
      fireEvent.click(menuItem('Model info…'));
      const dialog = screen.getByRole('dialog', { name: 'Model info' });
      expect(within(dialog).getByLabelText('Namespace 1')).toHaveValue(
        'http://example.com/NodeWeaver/Sample',
      );
      fireEvent.click(within(dialog).getByRole('button', { name: 'Add namespace' }));
      fireEvent.change(within(dialog).getByLabelText('Namespace 2'), {
        target: { value: 'urn:di' },
      });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Apply' }));

      await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
      expect(applyMock).toHaveBeenCalledWith({
        type: 'updateModelInfo',
        namespaceUris: ['http://example.com/NodeWeaver/Sample', 'urn:di'],
        models: [
          {
            modelUri: 'http://example.com/NodeWeaver/Sample',
            version: '1.0.0',
            publicationDate: undefined,
            requiredModels: [],
          },
        ],
      });
      expect(screen.getByLabelText('Unsaved changes')).toBeInTheDocument();
    });

    it('creates the NamespaceMetadata from the dialog', async () => {
      renderInEnglish(<App />);
      await openFile();
      applyMock.mockResolvedValueOnce({ ...sampleView, dirty: true, canUndo: true });
      fireEvent.click(menuItem('Model info…'));
      const dialog = screen.getByRole('dialog', { name: 'Model info' });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Create NamespaceMetadata' }));

      await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
      expect(applyMock).toHaveBeenCalledWith({ type: 'addNamespaceMetadata' });
      expect(screen.getByLabelText('Unsaved changes')).toBeInTheDocument();
    });

    it('shows why the NamespaceMetadata could not be created', async () => {
      renderInEnglish(<App />);
      await openFile();
      applyMock.mockRejectedValueOnce({ code: 'noOwnNamespace', message: '' });
      fireEvent.click(menuItem('Model info…'));
      const dialog = screen.getByRole('dialog', { name: 'Model info' });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Create NamespaceMetadata' }));
      expect(await within(dialog).findByRole('alert')).toHaveTextContent(
        'The NodeSet has no namespace of its own',
      );
    });

    it('keeps the dialog open and shows why the change failed', async () => {
      renderInJapanese(<App />);
      pickMock.mockResolvedValueOnce('/models/model.xml');
      openMock.mockResolvedValueOnce(sampleView);
      fireEvent.click(menuItem('NodeSet を開く…'));
      await screen.findByRole('tree', { name: 'ノード' });
      applyMock.mockRejectedValueOnce({
        code: 'namespaceInUse',
        index: '1',
        uri: 'http://example.com/NodeWeaver/Sample',
        message: 'Namespace 1 is still in use and cannot be removed',
      });
      fireEvent.click(menuItem('モデル情報…'));
      const dialog = screen.getByRole('dialog', { name: 'モデル情報' });
      fireEvent.click(within(dialog).getByRole('button', { name: '名前空間 1 を削除' }));
      fireEvent.click(within(dialog).getByRole('button', { name: '適用' }));

      expect(await within(dialog).findByRole('alert')).toHaveTextContent(
        '名前空間 1（http://example.com/NodeWeaver/Sample）はまだ使われているので削除できません',
      );
      fireEvent.click(within(dialog).getByRole('button', { name: 'キャンセル' }));
      expect(screen.queryByRole('dialog')).toBeNull();
    });
  });

  describe('reference NodeSets', () => {
    const withReferences: EditorView = { ...sampleView, references: diReferences };

    it('reloads the reference NodeSets of the last run at startup', async () => {
      restoreMock.mockResolvedValueOnce({ loaded: ['Opc.Ua.Di.NodeSet2.xml'], failed: [] });
      renderInEnglish(<App />);
      await waitFor(() =>
        expect(screen.getByTestId('status-text')).toHaveTextContent('Reloaded 1 reference NodeSet'),
      );
      expect(restoreMock).toHaveBeenCalledTimes(1);
      expect(screen.queryByRole('alert')).toBeNull();
    });

    it('says which reference NodeSets could not be reloaded', async () => {
      restoreMock.mockResolvedValueOnce({
        loaded: ['Opc.Ua.NodeSet2.xml', 'Opc.Ua.Di.NodeSet2.xml'],
        failed: [
          {
            path: '/gone/Opc.Ua.Machinery.NodeSet2.xml',
            error: {
              code: 'readFailed',
              path: '/gone/Opc.Ua.Machinery.NodeSet2.xml',
              reason: 'notFound',
              detail: 'No such file',
              message: 'Failed to read',
            },
          },
          {
            path: '/locked.xml',
            error: {
              code: 'readFailed',
              path: '/locked.xml',
              reason: 'permissionDenied',
              detail: 'Permission denied',
              message: 'Failed to read',
            },
          },
        ],
      });
      renderInJapanese(<App />);
      expect(await screen.findByRole('alert')).toHaveTextContent(
        '次の参照用 NodeSet を読み込み直せなかったため、今後は読み込みません: /gone/Opc.Ua.Machinery.NodeSet2.xml が見つかりません / /locked.xml を読み込む権限がありません',
      );
      expect(screen.getByTestId('status-text')).toHaveTextContent(
        '参照用 NodeSet を 2 件読み込み直しました',
      );
    });

    it('keeps working when reference NodeSets cannot be reloaded at all', async () => {
      restoreMock.mockRejectedValueOnce(new Error('not in Tauri'));
      renderInEnglish(<App />);
      await waitFor(() => expect(restoreMock).toHaveBeenCalledTimes(1));
      expect(screen.queryByRole('alert')).toBeNull();
      expect(screen.getByTestId('status-text')).toHaveTextContent('Ready');
    });

    it('shows the reloaded NodeSets in a file opened before they were reloaded', async () => {
      let finish: (report: Awaited<ReturnType<typeof restoreReferenceNodeSets>>) => void = () => {};
      restoreMock.mockReturnValueOnce(new Promise((resolve) => (finish = resolve)));
      renderInEnglish(<App />);
      await openFile();
      finish({ loaded: ['Opc.Ua.Di.NodeSet2.xml'], failed: [], view: withReferences });
      await waitFor(() =>
        expect(screen.getByTestId('status-text')).toHaveTextContent('Reloaded 1 reference NodeSet'),
      );
      fireEvent.click(menuItem('Reference NodeSets…'));
      expect(screen.getByRole('cell', { name: 'Opc.Ua.Di.NodeSet2.xml' })).toBeInTheDocument();
    });

    it('points out required models that are not loaded', async () => {
      const missing: EditorView = {
        ...sampleView,
        references: {
          ...diReferences,
          missingModels: [{ modelUri: DI_URI }, { modelUri: 'urn:other' }],
        },
      };
      renderInEnglish(<App />);
      await openFile('/models/model.xml', missing);
      const notice = screen.getByRole('status');
      expect(notice).toHaveTextContent('2 required model NodeSets are missing or outdated');
      fireEvent.click(within(notice).getByRole('button', { name: 'Check reference NodeSets' }));
      const dialog = screen.getByRole('dialog', { name: 'Reference NodeSets' });
      expect(
        within(within(dialog).getByRole('region', { name: 'Missing required models' })).getByText(
          'urn:other',
        ),
      ).toBeInTheDocument();
    });

    it('points out a single missing required model in Japanese', async () => {
      renderInJapanese(<App />);
      pickMock.mockResolvedValueOnce('/models/model.xml');
      openMock.mockResolvedValueOnce({
        ...sampleView,
        references: { ...diReferences, missingModels: [{ modelUri: DI_URI }] },
      });
      fireEvent.click(menuItem('NodeSet を開く…'));
      await screen.findByRole('tree');
      expect(screen.getByRole('status')).toHaveTextContent(
        'RequiredModel の NodeSet が 1 件足りません',
      );
      expect(screen.getByRole('button', { name: '参照 NodeSet を確認' })).toBeInTheDocument();
    });

    function datalistValues(input: HTMLElement): string[] {
      const list = document.getElementById(input.getAttribute('list') ?? '');
      return Array.from(list?.querySelectorAll('option') ?? []).map((option) => option.value);
    }

    it('loads NodeSets for reference and offers their types', async () => {
      renderInEnglish(<App />);
      expect(menuItem('Reference NodeSets…')).toBeDisabled();
      await openFile();
      fireEvent.click(menuItem('Reference NodeSets…'));
      const dialog = screen.getByRole('dialog', { name: 'Reference NodeSets' });
      expect(within(dialog).getByText('No reference NodeSets are loaded')).toBeInTheDocument();

      pickMock.mockResolvedValueOnce('/ua/Opc.Ua.Di.NodeSet2.xml');
      loadReferenceMock.mockResolvedValueOnce(withReferences);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Load NodeSet…' }));
      expect(
        await within(dialog).findByRole('cell', { name: 'Opc.Ua.Di.NodeSet2.xml' }),
      ).toBeInTheDocument();
      expect(loadReferenceMock).toHaveBeenCalledWith('/ua/Opc.Ua.Di.NodeSet2.xml');
      expect(screen.queryByLabelText('Unsaved changes')).toBeNull();
      fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
      expect(screen.queryByRole('dialog')).toBeNull();

      select('Temperature');
      expect(datalistValues(screen.getByLabelText('DataType'))).toContain('ns=2;i=6244');
      const reference = screen.getByRole('form', { name: 'Add reference' });
      expect(datalistValues(within(reference).getByLabelText('Target'))).toContain('ns=2;i=1002');
      expect(
        within(within(reference).getByLabelText('ReferenceType')).getByRole('option', {
          name: 'ConnectsTo (ns=2;i=6031)',
        }),
      ).toBeInTheDocument();
    });

    it('instantiates non-abstract ObjectTypes of reference NodeSets', async () => {
      const topologyElementType: UANode = {
        nodeClass: 'ObjectType',
        references: [],
        nodeId: 'ns=2;i=1001',
        browseName: '2:TopologyElementType',
        displayName: { text: 'TopologyElementType' },
        isAbstract: true,
      };
      renderInEnglish(<App />);
      await openFile('/models/model.xml', {
        ...withReferences,
        references: {
          ...diReferences,
          nodes: [...diReferences.nodes, topologyElementType],
        },
      });
      const addNode = screen.getByRole('form', { name: 'Add node' });
      const options = within(within(addNode).getByLabelText('TypeDefinition'))
        .getAllByRole('option')
        .map((option) => option.textContent);
      expect(options).toContain('DeviceType (ns=2;i=1002)');
      expect(options).not.toContain('TopologyElementType (ns=2;i=1001)');

      applyMock.mockResolvedValue({ ...withReferences, canUndo: true });
      fireEvent.change(within(addNode).getByLabelText('TypeDefinition'), {
        target: { value: 'ns=2;i=1002' },
      });
      fireEvent.change(within(addNode).getByLabelText('BrowseName'), {
        target: { value: '1:Device1' },
      });
      fireEvent.click(within(addNode).getByRole('button', { name: 'Add node' }));
      await waitFor(() =>
        expect(applyMock).toHaveBeenCalledWith({
          type: 'instantiate',
          typeId: 'ns=2;i=1002',
          browseName: '1:Device1',
        }),
      );

      select('SampleDevice');
      const addChild = screen.getByRole('form', { name: 'Add child' });
      fireEvent.change(within(addChild).getByLabelText('NodeClass'), {
        target: { value: 'Object' },
      });
      expect(
        within(within(addChild).getByLabelText('TypeDefinition')).getByRole('option', {
          name: 'DeviceType (ns=2;i=1002)',
        }),
      ).toBeInTheDocument();
    });

    it('does nothing when no file is chosen', async () => {
      renderInEnglish(<App />);
      await openFile();
      fireEvent.click(menuItem('Reference NodeSets…'));
      pickMock.mockResolvedValueOnce(null);
      fireEvent.click(screen.getByRole('button', { name: 'Load NodeSet…' }));
      await waitFor(() => expect(pickMock).toHaveBeenCalledTimes(2));
      expect(loadReferenceMock).not.toHaveBeenCalled();
      expect(screen.getByRole('dialog', { name: 'Reference NodeSets' })).toBeInTheDocument();
    });

    it('removes NodeSets and shows failures in the dialog', async () => {
      renderInJapanese(<App />);
      pickMock.mockResolvedValueOnce('/models/model.xml');
      openMock.mockResolvedValueOnce(withReferences);
      fireEvent.click(menuItem('NodeSet を開く…'));
      await screen.findByRole('tree', { name: 'ノード' });
      fireEvent.click(menuItem('参照 NodeSet…'));
      const dialog = screen.getByRole('dialog', { name: '参照 NodeSet' });

      removeReferenceMock.mockRejectedValueOnce({
        code: 'referenceNotLoaded',
        uri: DI_URI,
        message: `No reference NodeSet defines ${DI_URI}`,
      });
      fireEvent.click(
        within(dialog).getByRole('button', { name: 'Opc.Ua.Di.NodeSet2.xml を外す' }),
      );
      expect(await within(dialog).findByRole('alert')).toHaveTextContent(
        `${DI_URI} を定義する参照 NodeSet は読み込まれていません`,
      );
      expect(removeReferenceMock).toHaveBeenCalledWith(DI_URI);

      removeReferenceMock.mockResolvedValueOnce(sampleView);
      fireEvent.click(
        within(dialog).getByRole('button', { name: 'Opc.Ua.Di.NodeSet2.xml を外す' }),
      );
      expect(
        await within(dialog).findByText('参照 NodeSet はまだ読み込まれていません'),
      ).toBeInTheDocument();
      expect(within(dialog).queryByRole('alert')).toBeNull();

      pickMock.mockResolvedValueOnce('/ua/broken.xml');
      loadReferenceMock.mockRejectedValueOnce({
        code: 'unexpectedRoot',
        element: 'Foo',
        message: 'Root element must be UANodeSet, found Foo',
      });
      fireEvent.click(within(dialog).getByRole('button', { name: 'NodeSet を読み込む…' }));
      expect(await within(dialog).findByRole('alert')).toHaveTextContent('Foo');
    });
  });

  it('hides the issue panel when there are no issues', async () => {
    renderInEnglish(<App />);
    await openFile();
    expect(screen.queryByRole('region', { name: /Validation issues/ })).toBeNull();
  });

  it('clears the selection when another file is opened', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('SampleDevice');

    pickMock.mockResolvedValueOnce('C:\\models\\other.xml');
    openMock.mockResolvedValueOnce(sampleView);
    fireEvent.click(menuItem('Open NodeSet…'));

    expect(await screen.findByText('Loaded 4 nodes from other.xml')).toBeInTheDocument();
    expect(screen.getByText('Select a node to see its attributes')).toBeInTheDocument();
  });

  it('saves edited attributes and shows the updated node', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('SampleDevice');

    const renamed = {
      ...sampleOverview.nodes[0],
      displayName: { text: 'Device' },
    };
    applyMock.mockResolvedValueOnce(
      viewWith([renamed, ...sampleOverview.nodes.slice(1)], {
        canUndo: true,
        focusNodeId: 'ns=1;i=1001',
      }),
    );
    fireEvent.change(screen.getByLabelText('DisplayName'), {
      target: { value: 'Device' },
    });
    fireEvent.click(applyAttributesButton());

    await waitFor(() => expect(detailsHeading()).toHaveTextContent('Device'));
    expect(applyMock).toHaveBeenCalledWith({
      type: 'updateNode',
      nodeId: 'ns=1;i=1001',
      browseName: '1:SampleDevice',
      displayName: { text: 'Device' },
    });
    expect(screen.getByRole('treeitem', { name: 'Device' })).toBeInTheDocument();
    expect(menuItem('Undo')).toBeEnabled();
  });

  it('adds a child and selects it', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('Temperature');

    const child: UANode = {
      nodeClass: 'Variable',
      nodeId: 'ns=1;i=1004',
      browseName: '1:Offset',
      displayName: { text: 'Offset' },
      references: [
        {
          referenceType: 'HasComponent',
          isForward: false,
          target: 'ns=1;i=1002',
        },
      ],
      dataType: 'i=24',
      valueRank: -1,
      accessLevel: 1,
      userAccessLevel: 1,
      historizing: false,
    };
    applyMock.mockResolvedValueOnce({
      overview: {
        ...sampleOverview,
        nodes: [...sampleOverview.nodes, child],
        tree: [
          {
            index: 0,
            children: [
              {
                index: 1,
                children: [
                  { index: 2, children: [] },
                  { index: 4, children: [] },
                ],
              },
            ],
          },
          { index: 3, children: [] },
        ],
      },
      canUndo: true,
      canRedo: false,
      dirty: true,
      droppedContent: [],
      focusNodeId: 'ns=1;i=1004',
      references: { nodesets: [], nodes: [], missingModels: [] },
    });
    fireEvent.change(screen.getByLabelText('Child BrowseName'), {
      target: { value: '1:Offset' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Add child' }));

    await waitFor(() => expect(detailsHeading()).toHaveTextContent('Offset'));
    expect(applyMock).toHaveBeenCalledWith({
      type: 'addNode',
      nodeClass: 'Variable',
      browseName: '1:Offset',
      parent: { nodeId: 'ns=1;i=1002', referenceType: 'HasComponent' },
    });
    expect(screen.getByRole('treeitem', { name: 'Offset' })).toHaveAttribute(
      'aria-selected',
      'true',
    );
  });

  it('deletes the selected node after confirmation', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('Reset');

    confirmMock.mockResolvedValueOnce(true);
    applyMock.mockResolvedValueOnce(viewWithoutReset({ canUndo: true }));
    fireEvent.click(screen.getByRole('button', { name: 'Delete node' }));

    expect(await screen.findByText('Select a node to see its attributes')).toBeInTheDocument();
    expect(confirmMock).toHaveBeenCalledWith(messages.en.deleteDialog('Reset'));
    expect(applyMock).toHaveBeenCalledWith({
      type: 'deleteNode',
      nodeId: 'ns=1;i=2000',
    });
  });

  it('duplicates and moves the selected node', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('Reset');

    applyMock.mockResolvedValueOnce({ ...sampleView, canUndo: true, dirty: true });
    fireEvent.click(screen.getByRole('button', { name: 'Duplicate node' }));
    await screen.findByLabelText('Unsaved changes');
    expect(applyMock).toHaveBeenLastCalledWith({ type: 'duplicateNode', nodeId: 'ns=1;i=2000' });

    select('Reset');
    applyMock.mockRejectedValueOnce({
      code: 'moveIntoOwnSubtree',
      nodeId: 'ns=1;i=2000',
      message: 'ns=1;i=2000 cannot be moved under itself or one of its children',
    });
    const form = screen.getByRole('form', { name: 'Move to another parent' });
    fireEvent.change(within(form).getByLabelText('New parent'), {
      target: { value: 'ns=1;i=1001' },
    });
    fireEvent.click(within(form).getByRole('button', { name: 'Move' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'ns=1;i=2000 cannot be moved under itself or one of its children',
    );
    expect(applyMock).toHaveBeenLastCalledWith({
      type: 'moveNode',
      nodeId: 'ns=1;i=2000',
      parent: { nodeId: 'ns=1;i=1001', referenceType: 'HasComponent' },
    });
  });

  it('changes and renumbers NodeIds, then shows the node under its new NodeId', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('Reset');

    applyMock.mockResolvedValueOnce({
      ...sampleView,
      canUndo: true,
      dirty: true,
      focusNodeId: 'ns=1;i=1001',
    });
    const change = screen.getByRole('form', { name: 'Change NodeId' });
    fireEvent.change(within(change).getByLabelText('New NodeId'), {
      target: { value: 'ns=1;s=Reset' },
    });
    fireEvent.click(within(change).getByRole('button', { name: 'Change' }));
    await screen.findByLabelText('Unsaved changes');
    expect(applyMock).toHaveBeenLastCalledWith({
      type: 'changeNodeId',
      nodeId: 'ns=1;i=2000',
      newNodeId: 'ns=1;s=Reset',
    });
    // 編集で注目するノード（新しい NodeId のノード）を選ぶ
    expect(screen.getByRole('form', { name: 'Change NodeId' })).toBeInTheDocument();
    expect(screen.getByLabelText('New NodeId')).toHaveValue('ns=1;i=1001');

    applyMock.mockRejectedValueOnce({
      code: 'notNumericNodeId',
      nodeId: 'ns=1;s=A',
      message: '',
    });
    const renumber = screen.getByRole('form', { name: 'Renumber with children' });
    fireEvent.change(within(renumber).getByLabelText('First NodeId'), {
      target: { value: 'ns=1;s=A' },
    });
    fireEvent.click(within(renumber).getByRole('button', { name: 'Renumber' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Renumbering starts from a numeric NodeId such as ns=1;i=1000, not ns=1;s=A',
    );
    expect(applyMock).toHaveBeenLastCalledWith({
      type: 'renumberNodes',
      nodeIds: ['ns=1;i=1001'],
      first: 'ns=1;s=A',
    });
  });

  describe('multiple selection', () => {
    it('renumbers several nodes at once and selects the first one', async () => {
      renderInEnglish(<App />);
      await openFile();
      select('SampleDevice');
      fireEvent.click(screen.getByRole('button', { name: 'Select Reset' }), { metaKey: true });

      applyMock.mockResolvedValueOnce({
        ...sampleView,
        canUndo: true,
        dirty: true,
        focusNodeId: 'ns=1;i=2000',
      });
      const form = screen.getByRole('form', { name: 'Renumber 2 nodes with children' });
      fireEvent.change(within(form).getByLabelText('First NodeId'), {
        target: { value: 'ns=1;i=5000' },
      });
      fireEvent.click(within(form).getByRole('button', { name: 'Renumber' }));
      await screen.findByLabelText('Unsaved changes');
      expect(applyMock).toHaveBeenLastCalledWith({
        type: 'renumberNodes',
        nodeIds: ['ns=1;i=1001', 'ns=1;i=2000'],
        first: 'ns=1;i=5000',
      });
      // 番号が変わるので、選択は最初のノードだけにする
      expect(screen.queryByRole('heading', { name: '2 nodes selected' })).toBeNull();
      expect(screen.getByLabelText('New NodeId')).toHaveValue('ns=1;i=2000');
    });

    function addToSelection(name: string) {
      fireEvent.click(screen.getByRole('button', { name: `Select ${name}` }), { metaKey: true });
    }

    it('acts on several nodes at once', async () => {
      renderInEnglish(<App />);
      await openFile();
      select('SampleDevice');
      addToSelection('Reset');
      expect(screen.getByRole('heading', { name: '2 nodes selected' })).toBeInTheDocument();
      expect(screen.queryByRole('tablist', { name: 'Node views' })).toBeNull();

      applyMock.mockResolvedValueOnce({ ...sampleView, canUndo: true, dirty: true });
      fireEvent.click(screen.getByRole('button', { name: 'Duplicate 2 nodes' }));
      await screen.findByLabelText('Unsaved changes');
      expect(applyMock).toHaveBeenLastCalledWith({
        type: 'duplicateNodes',
        nodeIds: ['ns=1;i=1001', 'ns=1;i=2000'],
      });
      // 編集のあとも選んだままにする
      expect(screen.getByRole('heading', { name: '2 nodes selected' })).toBeInTheDocument();

      applyMock.mockResolvedValueOnce({ ...sampleView, canUndo: true, dirty: true });
      const form = screen.getByRole('form', { name: 'Move 2 nodes to another parent' });
      fireEvent.change(within(form).getByLabelText('New parent'), { target: { value: 'i=85' } });
      fireEvent.change(within(form).getByLabelText('ReferenceType'), {
        target: { value: 'Organizes' },
      });
      fireEvent.click(within(form).getByRole('button', { name: 'Move' }));
      await waitFor(() =>
        expect(applyMock).toHaveBeenLastCalledWith({
          type: 'moveNodes',
          nodeIds: ['ns=1;i=1001', 'ns=1;i=2000'],
          parent: { nodeId: 'i=85', referenceType: 'Organizes' },
        }),
      );

      confirmMock.mockResolvedValueOnce(false);
      fireEvent.click(screen.getByRole('button', { name: 'Delete 2 nodes' }));
      await waitFor(() =>
        expect(confirmMock).toHaveBeenCalledWith(messages.en.deleteNodesDialog(2)),
      );
      expect(applyMock).toHaveBeenCalledTimes(2);

      confirmMock.mockResolvedValueOnce(true);
      applyMock.mockResolvedValueOnce(viewWithoutReset({ canUndo: true }));
      fireEvent.click(screen.getByRole('button', { name: 'Delete 2 nodes' }));
      await waitFor(() =>
        expect(applyMock).toHaveBeenLastCalledWith({
          type: 'deleteNodes',
          nodeIds: ['ns=1;i=1001', 'ns=1;i=2000'],
        }),
      );
      // 消えたノードは選択から外れ、残った 1 つの詳細を表示する
      expect(
        await screen.findByRole('heading', { level: 2, name: 'SampleDevice' }),
      ).toBeInTheDocument();
    });

    it('goes back to one node with a plain click', async () => {
      renderInEnglish(<App />);
      await openFile();
      select('SampleDevice');
      addToSelection('Reset');
      addToSelection('Reset');
      expect(detailsHeading()).toHaveTextContent('SampleDevice');
      addToSelection('Reset');
      select('Reset');
      expect(detailsHeading()).toHaveTextContent('Reset');
      expect(screen.queryByRole('heading', { name: /nodes selected/ })).toBeNull();
    });

    it('can select nothing by removing the last node', async () => {
      renderInEnglish(<App />);
      await openFile();
      select('Reset');
      addToSelection('Reset');
      expect(screen.getByText('Select a node to see its attributes')).toBeInTheDocument();
    });
  });

  describe('copy, paste, keyboard and drag and drop', () => {
    function addToSelection(name: string) {
      fireEvent.click(screen.getByRole('button', { name: `Select ${name}` }), { metaKey: true });
    }
    const status = () => screen.getByTestId('status-text');
    const edited = (extra: Partial<EditorView> = {}) => ({
      ...sampleView,
      canUndo: true,
      dirty: true,
      ...extra,
    });

    it('copies and pastes nodes with the menu and the keyboard', async () => {
      renderInEnglish(<App />);
      await openFile();
      expect(menuItem('Copy Nodes')).toBeDisabled();
      expect(menuItem('Paste Nodes')).toBeDisabled();

      select('Temperature');
      copyMock.mockResolvedValueOnce(1);
      fireEvent.keyDown(window, { key: 'c', metaKey: true });
      await waitFor(() => expect(status()).toHaveTextContent('Copied 1 node'));
      expect(copyMock).toHaveBeenLastCalledWith(['ns=1;i=1002']);
      expect(menuItem('Paste Nodes')).toBeEnabled();
      expect(menuItem('Paste Nodes')).toHaveAttribute('title', 'Paste under Temperature (⌘V)');

      pasteMock.mockResolvedValueOnce(edited({ focusNodeId: 'ns=1;i=2000' }));
      fireEvent.keyDown(window, { key: 'v', metaKey: true });
      await waitFor(() => expect(status()).toHaveTextContent('Pasted 1 node'));
      expect(pasteMock).toHaveBeenLastCalledWith('ns=1;i=1002');
      // 貼り付けたノードを選ぶ
      expect(detailsHeading()).toHaveTextContent('Reset');

      // 何も選んでいなければ最上位に貼り付ける
      addToSelection('Reset');
      expect(menuItem('Copy Nodes')).toBeDisabled();
      expect(menuItem('Paste Nodes')).toHaveAttribute('title', 'Paste at the top level (⌘V)');
      pasteMock.mockResolvedValueOnce(edited());
      fireEvent.click(menuItem('Paste Nodes'));
      await waitFor(() => expect(pasteMock).toHaveBeenLastCalledWith(null));

      // メニューでも複数のノードをコピーできる
      select('SampleDevice');
      addToSelection('Reset');
      copyMock.mockResolvedValueOnce(2);
      fireEvent.click(menuItem('Copy Nodes'));
      await waitFor(() => expect(status()).toHaveTextContent('Copied 2 nodes'));
      expect(copyMock).toHaveBeenLastCalledWith(['ns=1;i=1001', 'ns=1;i=2000']);
    });

    it('leaves copy and paste of text to the text fields', async () => {
      renderInEnglish(<App />);
      await openFile();
      select('SampleDevice');
      fireEvent.keyDown(screen.getByDisplayValue('1:SampleDevice'), { key: 'c', metaKey: true });
      fireEvent.keyDown(screen.getByDisplayValue('1:SampleDevice'), { key: 'v', metaKey: true });
      const selection = vi
        .spyOn(window, 'getSelection')
        .mockReturnValue({ isCollapsed: false } as Selection);
      fireEvent.keyDown(window, { key: 'c', metaKey: true });
      selection.mockRestore();
      // 何もコピーしていなければ貼り付けない
      fireEvent.keyDown(window, { key: 'v', metaKey: true });
      expect(copyMock).not.toHaveBeenCalled();
      expect(pasteMock).not.toHaveBeenCalled();
    });

    it('shows why nodes could not be copied or pasted', async () => {
      renderInEnglish(<App />);
      await openFile();
      select('Reset');
      copyMock.mockRejectedValueOnce({ code: 'nodeNotFound', nodeId: 'ns=1;i=2000', message: '' });
      fireEvent.keyDown(window, { key: 'c', metaKey: true });
      expect(await screen.findByRole('alert')).toHaveTextContent('ns=1;i=2000');

      copyMock.mockResolvedValueOnce(1);
      fireEvent.click(menuItem('Copy Nodes'));
      await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
      pasteMock.mockRejectedValueOnce({
        code: 'cannotPasteInto',
        nodeId: 'ns=1;i=2000',
        message: '',
      });
      fireEvent.click(menuItem('Paste Nodes'));
      expect(await screen.findByRole('alert')).toHaveTextContent(
        'Nodes cannot be pasted under ns=1;i=2000',
      );
    });

    it('duplicates, deletes and searches with the keyboard', async () => {
      renderInEnglish(<App />);
      await openFile();
      // 選んでいなければ何もしない
      fireEvent.keyDown(window, { key: 'd', metaKey: true });
      fireEvent.keyDown(window, { key: 'Delete' });
      expect(applyMock).not.toHaveBeenCalled();
      expect(confirmMock).not.toHaveBeenCalled();

      select('Temperature');
      expect(screen.getByRole('button', { name: 'Duplicate node' })).toHaveAttribute(
        'aria-keyshortcuts',
        'Meta+D',
      );
      expect(screen.getByRole('button', { name: 'Delete node' })).toHaveAttribute(
        'aria-keyshortcuts',
        'Delete',
      );
      applyMock.mockResolvedValueOnce(edited());
      fireEvent.keyDown(window, { key: 'd', metaKey: true });
      await waitFor(() =>
        expect(applyMock).toHaveBeenLastCalledWith({
          type: 'duplicateNode',
          nodeId: 'ns=1;i=1002',
        }),
      );

      // 入力欄の中の Backspace は文字を消すだけ
      fireEvent.keyDown(screen.getByDisplayValue('1:Temperature'), { key: 'Backspace' });
      expect(confirmMock).not.toHaveBeenCalled();
      confirmMock.mockResolvedValueOnce(true);
      applyMock.mockResolvedValueOnce(edited());
      fireEvent.keyDown(window, { key: 'Backspace' });
      await waitFor(() =>
        expect(applyMock).toHaveBeenLastCalledWith({ type: 'deleteNode', nodeId: 'ns=1;i=1002' }),
      );
      expect(confirmMock).toHaveBeenCalledWith(messages.en.deleteDialog('Temperature'));

      select('SampleDevice');
      addToSelection('Reset');
      expect(screen.getByRole('button', { name: 'Duplicate 2 nodes' })).toHaveAttribute(
        'title',
        '⌘D',
      );
      expect(screen.getByRole('button', { name: 'Delete 2 nodes' })).toHaveAttribute('title', '⌫');
      applyMock.mockResolvedValueOnce(edited());
      fireEvent.keyDown(window, { key: 'D', ctrlKey: true });
      await waitFor(() =>
        expect(applyMock).toHaveBeenLastCalledWith({
          type: 'duplicateNodes',
          nodeIds: ['ns=1;i=1001', 'ns=1;i=2000'],
        }),
      );
      confirmMock.mockResolvedValueOnce(false);
      fireEvent.keyDown(window, { key: 'Delete' });
      await waitFor(() =>
        expect(confirmMock).toHaveBeenLastCalledWith(messages.en.deleteNodesDialog(2)),
      );

      fireEvent.keyDown(window, { key: 'f', metaKey: true });
      expect(screen.getByRole('searchbox', { name: 'Search nodes' })).toHaveFocus();
    });

    it('moves nodes by dragging them onto another node', async () => {
      renderInEnglish(<App />);
      await openFile();
      select('Reset');
      const row = (name: string) =>
        screen.getByRole('button', { name: `Select ${name}` }).parentElement as HTMLElement;
      applyMock.mockResolvedValueOnce(edited({ focusNodeId: 'ns=1;i=2000' }));
      fireEvent.mouseDown(row('Reset'), { button: 0, clientX: 10, clientY: 60 });
      fireEvent.mouseMove(row('SampleDevice'), { clientX: 10, clientY: 10 });
      fireEvent.mouseUp(row('SampleDevice'));
      await waitFor(() =>
        expect(applyMock).toHaveBeenLastCalledWith({
          type: 'moveNodesInto',
          nodeIds: ['ns=1;i=2000'],
          parent: 'ns=1;i=1001',
        }),
      );
    });
  });

  describe('macOS menu bar', () => {
    async function menuHandler() {
      await waitFor(() => expect(menuActionMock).toHaveBeenCalledTimes(1));
      return menuActionMock.mock.calls[0][0];
    }
    const lastMenuState = () => menuStateMock.mock.lastCall?.[0] ?? {};

    it('tells the menu bar which items can be used now', async () => {
      renderInEnglish(<App />);
      await waitFor(() => expect(menuStateMock).toHaveBeenCalled());
      expect(lastMenuState()).toMatchObject({
        new: true,
        open: true,
        save: false,
        importNodes: false,
        undo: false,
        help: true,
      });
      await openFile('/models/model.xml', { ...sampleView, canUndo: true });
      await waitFor(() => expect(lastMenuState()).toMatchObject({ importNodes: true, undo: true }));
      // 変わらなければ知らせ直さない
      const calls = menuStateMock.mock.calls.length;
      select('Reset');
      select('Reset');
      expect(menuStateMock.mock.calls.length).toBeLessThanOrEqual(calls + 1);
    });

    it('opens the network view of the open NodeSet in its own window', async () => {
      renderInEnglish(<App />);
      expect(menuItem('Open Network View')).toBeDisabled();
      await openFile('/models/model.xml');
      openNetworkMock.mockResolvedValueOnce(undefined);
      fireEvent.click(menuItem('Open Network View'));
      await waitFor(() =>
        expect(openNetworkMock).toHaveBeenCalledWith('model.xml — Network view'),
      );

      openNetworkMock.mockRejectedValueOnce({
        code: 'windowFailed',
        detail: 'no display',
        message: '',
      });
      fireEvent.click(menuItem('Open Network View'));
      expect(
        await screen.findByText('Failed to open the window: no display'),
      ).toBeInTheDocument();
    });

    it('runs the items chosen in the menu bar', async () => {
      renderInEnglish(<App />);
      const handler = await menuHandler();
      // 今は使えない操作は何もしない
      act(() => handler('modelInfo'));
      expect(screen.queryByRole('dialog')).toBeNull();

      await openFile();
      act(() => handler('modelInfo'));
      expect(screen.getByRole('dialog', { name: 'Model info' })).toBeInTheDocument();
      fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
      act(() => handler('search'));
      expect(screen.getByLabelText('Search nodes')).toHaveFocus();
    });

    it('undoes the text of the focused field when chosen while typing', async () => {
      renderInEnglish(<App />);
      const handler = await menuHandler();
      await openFile('/models/model.xml', { ...sampleView, canUndo: true, canRedo: true });
      select('SampleDevice');
      const execCommand = vi.fn(() => true);
      Object.defineProperty(document, 'execCommand', { value: execCommand, configurable: true });
      screen.getByLabelText('DisplayName').focus();
      act(() => handler('undo'));
      act(() => handler('redo'));
      expect(execCommand.mock.calls).toEqual([['undo'], ['redo']]);
      expect(undoMock).not.toHaveBeenCalled();

      screen.getByLabelText('DisplayName').blur();
      undoMock.mockResolvedValueOnce({ ...sampleView, canUndo: true, canRedo: true });
      act(() => handler('undo'));
      await waitFor(() => expect(undoMock).toHaveBeenCalledTimes(1));
    });

    it('keeps Undo and Redo usable in the menu bar while a text field has focus', async () => {
      renderInEnglish(<App />);
      await openFile();
      await waitFor(() => expect(lastMenuState()).toMatchObject({ undo: false, redo: false }));
      act(() => screen.getByLabelText('Search nodes').focus());
      await waitFor(() => expect(lastMenuState()).toMatchObject({ undo: true, redo: true }));
      // ウインドウ内のメニューは、モデルの取り消しができるかどうかのまま
      fireEvent.click(within(screen.getByRole('menubar')).getByRole('menuitem', { name: 'Edit' }));
      expect(screen.getByRole('menuitem', { name: /^Undo/ })).toBeDisabled();
      act(() => screen.getByLabelText('Search nodes').blur());
      await waitFor(() => expect(lastMenuState()).toMatchObject({ undo: false, redo: false }));
    });
  });

  describe('recent files', () => {
    const recent = ['/models/Boiler.xml', '/models/Pump.xml'];

    function openRecentMenu() {
      fireEvent.click(within(screen.getByRole('menubar')).getByRole('menuitem', { name: 'File' }));
      fireEvent.mouseEnter(screen.getByRole('menuitem', { name: 'Open Recent' }));
      return screen.getByRole('menu', { name: 'Open Recent' });
    }

    it('opens a file chosen in Open Recent and refreshes the list', async () => {
      recentMock.mockResolvedValueOnce(recent);
      renderInEnglish(<App />);
      await waitFor(() => expect(recentMock).toHaveBeenCalledTimes(1));
      const menu = openRecentMenu();
      await within(menu).findByRole('menuitem', { name: 'Pump.xml' });

      recentMock.mockResolvedValueOnce(['/models/Pump.xml', '/models/Boiler.xml']);
      openMock.mockResolvedValueOnce(sampleView);
      fireEvent.click(within(menu).getByRole('menuitem', { name: 'Pump.xml' }));
      await screen.findByRole('tree', { name: 'Nodes' });
      expect(openMock).toHaveBeenCalledWith('/models/Pump.xml');
      expect(screen.getByTestId('file-name')).toHaveTextContent('Pump.xml');
      // 開いたファイルが先頭になった一覧を読み直す
      await waitFor(() => expect(recentMock).toHaveBeenCalledTimes(2));
      expect(itemsIn(openRecentMenu())).toEqual(['Pump.xml', 'Boiler.xml', 'Clear Menu']);
    });

    it('opens a file chosen in the macOS menu after asking to discard changes', async () => {
      renderInEnglish(<App />);
      await waitFor(() => expect(openRecentMock).toHaveBeenCalledTimes(1));
      const handler = openRecentMock.mock.calls[0][0];
      await openAndEdit();

      confirmMock.mockResolvedValueOnce(false);
      await act(async () => handler('/models/Pump.xml'));
      expect(confirmMock).toHaveBeenCalledTimes(1);
      expect(openMock).toHaveBeenCalledTimes(1);

      confirmMock.mockResolvedValueOnce(true);
      openMock.mockResolvedValueOnce(sampleView);
      await act(async () => handler('/models/Pump.xml'));
      await waitFor(() => expect(openMock).toHaveBeenLastCalledWith('/models/Pump.xml'));
      expect(screen.getByTestId('file-name')).toHaveTextContent('Pump.xml');

      // 開けなければ理由を示す
      openMock.mockRejectedValueOnce(new Error('gone'));
      await act(async () => handler('/models/Gone.xml'));
      expect(await screen.findByRole('alert')).toHaveTextContent('Gone.xml');
    });

    it('clears the recent files from the menu', async () => {
      recentMock.mockResolvedValueOnce(recent);
      renderInEnglish(<App />);
      await waitFor(() => expect(lastMenuStateOf()).toMatchObject({ clearRecent: true }));
      fireEvent.click(within(openRecentMenu()).getByRole('menuitem', { name: 'Clear Menu' }));
      await waitFor(() => expect(clearRecentMock).toHaveBeenCalledTimes(1));
      await waitFor(() => expect(lastMenuStateOf()).toMatchObject({ clearRecent: false }));
      expect(itemsIn(openRecentMenu())).toEqual(['Clear Menu']);
    });

    it('keeps working when the recent files cannot be read', async () => {
      recentMock.mockRejectedValueOnce(new Error('no access'));
      renderInEnglish(<App />);
      await waitFor(() => expect(recentMock).toHaveBeenCalled());
      expect(itemsIn(openRecentMenu())).toEqual(['Clear Menu']);
    });
  });

  describe('help and the sample NodeSet', () => {
    /** App が登録したメニュー項目のハンドラ */
    async function menuHandler() {
      await waitFor(() => expect(menuActionMock).toHaveBeenCalledTimes(1));
      return menuActionMock.mock.calls[0][0];
    }
    const sample = { name: 'BoilerPlant.NodeSet2.xml', view: sampleView };

    it('opens the help from the menu and from the empty state', async () => {
      renderInEnglish(<App />);
      const handler = await menuHandler();
      act(() => handler('help'));
      const dialog = screen.getByRole('dialog', { name: 'NodeWeaver Help' });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
      expect(screen.queryByRole('dialog')).toBeNull();

      const empty = screen.getByRole('main');
      fireEvent.click(within(empty).getByRole('button', { name: 'Help' }));
      expect(screen.getByRole('dialog', { name: 'NodeWeaver Help' })).toBeInTheDocument();
    });

    it('opens the sample NodeSet as an unsaved document', async () => {
      renderInEnglish(<App />);
      openSampleMock.mockResolvedValueOnce(sample);
      fireEvent.click(
        within(screen.getByRole('main')).getByRole('button', { name: 'Open sample NodeSet' }),
      );
      await screen.findByRole('tree', { name: 'Nodes' });
      expect(screen.getByTestId('file-name')).toHaveTextContent('BoilerPlant.NodeSet2.xml');
      expect(screen.getByTestId('status-text')).toHaveTextContent(
        'Opened the sample BoilerPlant.NodeSet2.xml',
      );

      // 保存先が無いので、上書き保存でもサンプルの名前を既定にして保存先を尋ねる
      applyMock.mockResolvedValueOnce({ ...sampleView, canUndo: true, dirty: true });
      select('SampleDevice');
      fireEvent.click(applyAttributesButton());
      await screen.findByLabelText('Unsaved changes');
      pickSaveMock.mockResolvedValueOnce(null);
      fireEvent.click(menuItem('Save'));
      await waitFor(() => expect(pickSaveMock).toHaveBeenCalledWith('BoilerPlant.NodeSet2.xml'));
      expect(saveMock).not.toHaveBeenCalled();
    });

    it('asks before replacing unsaved changes with the sample', async () => {
      renderInEnglish(<App />);
      const handler = await menuHandler();
      await openAndEdit();

      confirmMock.mockResolvedValueOnce(false);
      act(() => handler('openSample'));
      await waitFor(() =>
        expect(confirmMock).toHaveBeenCalledWith(messages.en.discardDialog('model.xml')),
      );
      expect(openSampleMock).not.toHaveBeenCalled();

      // ヘルプから開いたらヘルプを閉じる
      act(() => handler('help'));
      confirmMock.mockResolvedValueOnce(true);
      openSampleMock.mockResolvedValueOnce(sample);
      fireEvent.click(screen.getByRole('button', { name: 'Open sample NodeSet' }));
      await waitFor(() => expect(screen.getByTestId('file-name')).toHaveTextContent('BoilerPlant'));
      expect(screen.queryByRole('dialog')).toBeNull();
      expect(screen.queryByLabelText('Unsaved changes')).toBeNull();
    });

    it('opens a ModelDesign as an unsaved NodeSet', async () => {
      renderInEnglish(<App />);
      pickModelDesignMock.mockResolvedValueOnce(null);
      fireEvent.click(menuItem('Open ModelDesign…'));
      await waitFor(() => expect(pickModelDesignMock).toHaveBeenCalledTimes(1));
      expect(openModelDesignMock).not.toHaveBeenCalled();

      pickModelDesignMock.mockResolvedValueOnce('/designs/Boiler.ModelDesign.xml');
      openModelDesignMock.mockResolvedValueOnce({
        name: 'Boiler.NodeSet2.xml',
        view: sampleView,
        unresolved: [],
      });
      fireEvent.click(menuItem('Open ModelDesign…'));
      await screen.findByRole('tree', { name: 'Nodes' });
      expect(openModelDesignMock).toHaveBeenCalledWith('/designs/Boiler.ModelDesign.xml');
      expect(screen.getByTestId('file-name')).toHaveTextContent('Boiler.NodeSet2.xml');
      expect(screen.getByTestId('status-text')).toHaveTextContent(
        'Made Boiler.NodeSet2.xml from Boiler.ModelDesign.xml. Choose where to save it',
      );

      // 解決できなかった名前を知らせる
      pickModelDesignMock.mockResolvedValueOnce('/designs/Pump.ModelDesign.xml');
      openModelDesignMock.mockResolvedValueOnce({
        name: 'Pump.NodeSet2.xml',
        view: sampleView,
        unresolved: ['ua:NoSuchType', 'urn:other:MotorType'],
      });
      fireEvent.click(menuItem('Open ModelDesign…'));
      await waitFor(() =>
        expect(screen.getByTestId('status-text')).toHaveTextContent(
          'Made Pump.NodeSet2.xml from Pump.ModelDesign.xml. 2 names could not be resolved: ua:NoSuchType, urn:other:MotorType',
        ),
      );
    });

    it('asks before replacing unsaved changes with a ModelDesign and shows why it failed', async () => {
      renderInEnglish(<App />);
      const handler = await menuHandler();
      await openAndEdit();
      confirmMock.mockResolvedValueOnce(false);
      act(() => handler('openModelDesign'));
      await waitFor(() =>
        expect(confirmMock).toHaveBeenCalledWith(messages.en.discardDialog('model.xml')),
      );
      expect(pickModelDesignMock).not.toHaveBeenCalled();

      confirmMock.mockResolvedValueOnce(true);
      pickModelDesignMock.mockResolvedValueOnce('/designs/x.xml');
      openModelDesignMock.mockRejectedValueOnce({
        code: 'notModelDesign',
        element: 'UANodeSet',
        message: '',
      });
      act(() => handler('openModelDesign'));
      expect(await screen.findByRole('alert')).toHaveTextContent('UANodeSet');
      expect(screen.getByTestId('file-name')).toHaveTextContent('model.xml');
    });

    it('shows why the sample could not be opened', async () => {
      renderInEnglish(<App />);
      const handler = await menuHandler();
      openSampleMock.mockRejectedValueOnce({ code: 'malformedXml', detail: 'bad', message: '' });
      act(() => handler('openSample'));
      expect(await screen.findByRole('alert')).toHaveTextContent('bad');
    });

    it('stops listening to the menu when unmounted', async () => {
      const { unmount } = renderInEnglish(<App />);
      await menuHandler();
      await Promise.resolve();
      unmount();
      expect(unlistenMenu).toHaveBeenCalledTimes(1);
    });
  });

  describe('UA Cloud Library', () => {
    const devices = {
      identifier: 7,
      title: 'Devices',
      namespaceUri: 'http://opcfoundation.org/UA/DI/',
    };
    const page = (count: number, start = 0) =>
      Array.from({ length: count }, (_, i) => ({
        identifier: start + i + 100,
        title: `Model ${start + i}`,
        namespaceUri: `urn:model:${start + i}`,
      }));

    async function openCloudDialog(hasKey = true) {
      renderInEnglish(<App />);
      expect(menuItem('Search UA Cloud Library…')).toBeDisabled();
      await openFile();
      hasCloudKeyMock.mockResolvedValueOnce(hasKey);
      fireEvent.click(menuItem('Search UA Cloud Library…'));
      return screen.findByRole('dialog', { name: 'UA Cloud Library' });
    }

    it('saves the API key and searches page by page', async () => {
      const dialog = await openCloudDialog(false);
      expect(dialog).toHaveTextContent('No API key is set');
      setCloudKeyMock.mockResolvedValueOnce(undefined);
      hasCloudKeyMock.mockResolvedValueOnce(true);
      fireEvent.change(within(dialog).getByLabelText('API key'), { target: { value: 'CL-1' } });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Save API key' }));
      expect(await within(dialog).findByText('An API key is set.')).toBeInTheDocument();
      expect(setCloudKeyMock).toHaveBeenCalledWith('CL-1');

      searchCloudMock.mockResolvedValueOnce(page(50));
      fireEvent.change(within(dialog).getByRole('searchbox', { name: 'Keywords' }), {
        target: { value: 'model' },
      });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Search' }));
      await waitFor(() => expect(within(dialog).getAllByRole('row')).toHaveLength(51));
      expect(searchCloudMock).toHaveBeenCalledWith('model', 0);

      // 50 件ずつ続きを読む。足りなければ終わり
      searchCloudMock.mockResolvedValueOnce(page(3, 50));
      fireEvent.click(within(dialog).getByRole('button', { name: 'Show more' }));
      await waitFor(() => expect(within(dialog).getAllByRole('row')).toHaveLength(54));
      expect(searchCloudMock).toHaveBeenLastCalledWith('model', 50);
      expect(within(dialog).queryByRole('button', { name: 'Show more' })).toBeNull();

      // 失敗したら理由を出す
      searchCloudMock.mockRejectedValueOnce({ code: 'cloudUnauthorized', message: '' });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Search' }));
      expect(await within(dialog).findByRole('alert')).toHaveTextContent(
        'The UA Cloud Library did not accept the API key',
      );
      setCloudKeyMock.mockRejectedValueOnce({ code: 'cloudKeyStore', detail: 'locked', message: '' });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Delete API key' }));
      expect(await within(dialog).findByRole('alert')).toHaveTextContent('Keychain');
      fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
      expect(screen.queryByRole('dialog', { name: 'UA Cloud Library' })).toBeNull();
    });

    it('loads a found NodeSet as a reference', async () => {
      const dialog = await openCloudDialog();
      searchCloudMock.mockResolvedValueOnce([devices]);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Search' }));
      await within(dialog).findByRole('table');
      downloadCloudMock.mockResolvedValueOnce('/data/cloud-library/Devices.7.NodeSet2.xml');
      loadReferenceMock.mockResolvedValueOnce({ ...sampleView, references: diReferences });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Load Devices as a reference' }));
      await waitFor(() =>
        expect(screen.getByTestId('status-text')).toHaveTextContent(
          'Loaded Devices from the UA Cloud Library as a reference',
        ),
      );
      expect(downloadCloudMock).toHaveBeenCalledWith(7);
      expect(loadReferenceMock).toHaveBeenCalledWith('/data/cloud-library/Devices.7.NodeSet2.xml');
      expect(screen.getByRole('dialog', { name: 'UA Cloud Library' })).toBeInTheDocument();

      downloadCloudMock.mockRejectedValueOnce({ code: 'cloudNotFound', identifier: '7', message: '' });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Load Devices as a reference' }));
      expect(await within(dialog).findByRole('alert')).toHaveTextContent('has no NodeSet 7');
    });

    it('imports nodes from a found NodeSet', async () => {
      const dialog = await openCloudDialog();
      searchCloudMock.mockResolvedValueOnce([devices]);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Search' }));
      await within(dialog).findByRole('table');
      downloadCloudMock.mockResolvedValueOnce('/data/cloud-library/Devices.7.NodeSet2.xml');
      openImportMock.mockResolvedValueOnce({
        name: 'Devices.7.NodeSet2.xml',
        nodes: sampleOverview.nodes,
        tree: sampleOverview.tree,
      });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Import nodes from Devices' }));
      const importDialog = await screen.findByRole('dialog', { name: 'Import nodes' });
      expect(importDialog).toHaveTextContent('Devices.7.NodeSet2.xml');
      expect(openImportMock).toHaveBeenCalledWith('/data/cloud-library/Devices.7.NodeSet2.xml');
      expect(screen.queryByRole('dialog', { name: 'UA Cloud Library' })).toBeNull();
    });

    it('reports when the key store cannot be read', async () => {
      renderInEnglish(<App />);
      await openFile();
      hasCloudKeyMock.mockRejectedValueOnce({ code: 'cloudKeyStore', detail: 'locked', message: '' });
      fireEvent.click(menuItem('Search UA Cloud Library…'));
      expect(await screen.findByRole('alert')).toHaveTextContent('Keychain');
      expect(screen.queryByRole('dialog', { name: 'UA Cloud Library' })).toBeNull();
    });
  });

  describe('importing nodes', () => {
    const source = {
      name: 'Boilers.NodeSet2.xml',
      nodes: sampleOverview.nodes,
      tree: sampleOverview.tree,
    };

    async function openImportDialog() {
      renderInEnglish(<App />);
      expect(menuItem('Import nodes…')).toBeDisabled();
      await openFile();
      fireEvent.click(menuItem('Import nodes…'));
      const dialog = screen.getByRole('dialog', { name: 'Import nodes' });
      pickMock.mockResolvedValueOnce('/models/Boilers.NodeSet2.xml');
      openImportMock.mockResolvedValueOnce(source);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Choose NodeSet…' }));
      await within(dialog).findByRole('tree');
      return dialog;
    }

    it('imports the chosen nodes of another NodeSet', async () => {
      const dialog = await openImportDialog();
      expect(openImportMock).toHaveBeenCalledWith('/models/Boilers.NodeSet2.xml');
      expect(dialog).toHaveTextContent('Boilers.NodeSet2.xml');

      importMock.mockResolvedValueOnce({ ...sampleView, focusNodeId: 'ns=1;i=1003' });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Select Temperature' }));
      fireEvent.change(within(dialog).getByLabelText('Parent'), {
        target: { value: 'ns=1;i=1001' },
      });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Import' }));
      await waitFor(() =>
        expect(screen.queryByRole('dialog', { name: 'Import nodes' })).not.toBeInTheDocument(),
      );
      expect(importMock).toHaveBeenCalledWith(['ns=1;i=1002'], {
        nodeId: 'ns=1;i=1001',
        referenceType: 'Organizes',
      });
      expect(screen.getByTestId('status-text')).toHaveTextContent(
        'Imported 1 node with its children',
      );
      expect(screen.getByRole('treeitem', { name: 'Unit' })).toHaveAttribute(
        'aria-selected',
        'true',
      );

      // 取り込み元は開き直しても覚えている
      fireEvent.click(menuItem('Import nodes…'));
      expect(
        within(screen.getByRole('dialog', { name: 'Import nodes' })).getByRole('tree'),
      ).toBeInTheDocument();
    });

    it('keeps the dialog open to show why importing failed', async () => {
      const dialog = await openImportDialog();
      importMock.mockRejectedValueOnce({
        code: 'nodeNotFound',
        nodeId: 'ns=1;i=1001',
        message: 'Node ns=1;i=1001 was not found',
      });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Select SampleDevice' }));
      fireEvent.click(within(dialog).getByRole('button', { name: 'Import' }));
      expect(await within(dialog).findByRole('alert')).toHaveTextContent(
        'Node ns=1;i=1001 was not found',
      );
      expect(importMock).toHaveBeenCalledWith(['ns=1;i=1001'], null);

      pickMock.mockResolvedValueOnce('/models/broken.xml');
      openImportMock.mockRejectedValueOnce({
        code: 'emptyContent',
        message: 'The file is empty',
      });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Choose NodeSet…' }));
      expect(await within(dialog).findByRole('alert')).toHaveTextContent('The file is empty');

      // 選ぶのをやめても何も変えない
      pickMock.mockResolvedValueOnce(null);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Choose NodeSet…' }));
      await waitFor(() => expect(pickMock).toHaveBeenCalledTimes(4));
      expect(openImportMock).toHaveBeenCalledTimes(2);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
      expect(screen.queryByRole('dialog', { name: 'Import nodes' })).not.toBeInTheDocument();
    });
  });

  describe('exporting nodes', () => {
    it('exports the selected nodes next to the opened file', async () => {
      renderInEnglish(<App />);
      expect(menuItem('Export…')).toBeDisabled();
      await openFile();
      select('Temperature');
      fireEvent.click(menuItem('Export…'));
      const dialog = screen.getByRole('dialog', { name: 'Export nodes' });
      fireEvent.click(within(dialog).getByRole('radio', { name: 'Markdown' }));

      pickExportMock.mockResolvedValueOnce('/out/temperature.md');
      exportMock.mockResolvedValueOnce(undefined);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
      await waitFor(() =>
        expect(screen.queryByRole('dialog', { name: 'Export nodes' })).not.toBeInTheDocument(),
      );
      expect(pickExportMock).toHaveBeenCalledWith('markdown', '/models/model.md');
      expect(exportMock).toHaveBeenCalledWith(
        ['ns=1;i=1002'],
        'markdown',
        [],
        '/out/temperature.md',
      );
      expect(screen.getByTestId('status-text')).toHaveTextContent('Exported to temperature.md');
    });

    it('exports the selected nodes as a NodeSet without overwriting the opened file', async () => {
      renderInEnglish(<App />);
      await openFile();
      select('Temperature');
      fireEvent.click(menuItem('Export…'));
      const dialog = screen.getByRole('dialog', { name: 'Export nodes' });
      fireEvent.click(within(dialog).getByRole('radio', { name: 'NodeSet2 XML' }));
      pickExportMock.mockResolvedValueOnce('/out/temperature.xml');
      exportMock.mockResolvedValueOnce(undefined);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
      await waitFor(() => expect(exportMock).toHaveBeenCalled());
      expect(pickExportMock).toHaveBeenCalledWith('nodeSet', '/models/model.subset.xml');
      expect(exportMock).toHaveBeenCalledWith(
        ['ns=1;i=1002'],
        'nodeSet',
        [],
        '/out/temperature.xml',
      );
    });

    it('exports a ModelDesign next to the opened file', async () => {
      renderInEnglish(<App />);
      await openFile();
      fireEvent.click(menuItem('Export…'));
      const dialog = screen.getByRole('dialog', { name: 'Export nodes' });
      fireEvent.click(within(dialog).getByRole('radio', { name: 'ModelDesign XML' }));
      pickExportMock.mockResolvedValueOnce(null);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
      await waitFor(() =>
        expect(pickExportMock).toHaveBeenCalledWith('modelDesign', '/models/model.ModelDesign.xml'),
      );
    });

    it('exports a type dictionary next to the opened file', async () => {
      renderInEnglish(<App />);
      await openFile();
      fireEvent.click(menuItem('Export…'));
      const dialog = screen.getByRole('dialog', { name: 'Export nodes' });
      fireEvent.click(within(dialog).getByRole('radio', { name: 'Binary Schema (BSD)' }));
      pickExportMock.mockResolvedValueOnce(null);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
      await waitFor(() =>
        expect(pickExportMock).toHaveBeenCalledWith('binarySchema', '/models/model.Types.bsd'),
      );
    });

    it('exports a JSON Schema next to the opened file', async () => {
      renderInEnglish(<App />);
      await openFile();
      fireEvent.click(menuItem('Export…'));
      const dialog = screen.getByRole('dialog', { name: 'Export nodes' });
      fireEvent.click(within(dialog).getByRole('radio', { name: 'JSON Schema' }));
      pickExportMock.mockResolvedValueOnce(null);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
      await waitFor(() =>
        expect(pickExportMock).toHaveBeenCalledWith('jsonSchema', '/models/model.schema.json'),
      );
    });

    it('counts the Draft and Deprecated nodes and leaves them out', async () => {
      renderInEnglish(<App />);
      const nodes = sampleView.overview.nodes.map((node, index) =>
        index === 1 ? { ...node, releaseStatus: 'Draft' as const } : node,
      );
      await openFile('/models/model.xml', {
        ...sampleView,
        overview: { ...sampleView.overview, nodes },
      });
      fireEvent.click(menuItem('Export…'));
      const dialog = screen.getByRole('dialog', { name: 'Export nodes' });
      fireEvent.click(within(dialog).getByRole('checkbox', { name: 'Include Draft nodes (1)' }));
      expect(
        within(dialog).getByRole('checkbox', { name: 'Include Deprecated nodes (0)' }),
      ).toBeChecked();
      pickExportMock.mockResolvedValueOnce('/out/model.xml');
      exportMock.mockResolvedValueOnce(undefined);
      fireEvent.click(within(dialog).getByRole('radio', { name: 'NodeSet2 XML' }));
      fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
      await waitFor(() =>
        expect(exportMock).toHaveBeenCalledWith([], 'nodeSet', ['Draft'], '/out/model.xml'),
      );
    });

    it('exports every node of a new NodeSet and keeps the dialog open on failure', async () => {
      renderInEnglish(<App />);
      await createNew();

      fireEvent.click(menuItem('Export…'));
      const dialog = screen.getByRole('dialog', { name: 'Export nodes' });
      // 保存先を選ぶのをやめたら何もしない
      pickExportMock.mockResolvedValueOnce(null);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
      await waitFor(() => expect(pickExportMock).toHaveBeenCalledWith('csv', 'nodes.csv'));
      expect(exportMock).not.toHaveBeenCalled();

      pickExportMock.mockResolvedValueOnce('/out/nodes.csv');
      exportMock.mockRejectedValueOnce({
        code: 'writeFailed',
        path: '/out/nodes.csv',
        reason: 'permissionDenied',
        detail: 'denied',
        message: 'Failed to write /out/nodes.csv: denied',
      });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
      expect(await within(dialog).findByRole('alert')).toHaveTextContent(
        'You do not have permission to write /out/nodes.csv',
      );
      expect(exportMock).toHaveBeenCalledWith([], 'csv', [], '/out/nodes.csv');
      fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
      expect(screen.queryByRole('dialog', { name: 'Export nodes' })).not.toBeInTheDocument();
    });
  });

  describe('adding nodes from CSV', () => {
    const rows = [
      {
        line: 2,
        nodeClass: 'Variable',
        nodeId: 'ns=1;i=1003',
        browseName: '1:Unit',
        parent: 'ns=1;i=1001',
        problems: [],
      },
      {
        line: 3,
        nodeClass: 'Method',
        browseName: '1:Lonely',
        problems: [{ kind: 'needsParent' as const }],
      },
    ];

    it('previews the CSV and adds the nodes it can', async () => {
      renderInEnglish(<App />);
      expect(menuItem('Add from CSV…')).toBeDisabled();
      await openFile();

      // 選ぶのをやめたら何も開かない
      pickCsvMock.mockResolvedValueOnce(null);
      fireEvent.click(menuItem('Add from CSV…'));
      await waitFor(() => expect(pickCsvMock).toHaveBeenCalledTimes(1));
      expect(screen.queryByRole('dialog')).toBeNull();

      pickCsvMock.mockResolvedValueOnce('/in/nodes.csv');
      previewCsvMock.mockResolvedValueOnce(rows);
      fireEvent.click(menuItem('Add from CSV…'));
      const dialog = await screen.findByRole('dialog', { name: 'Add nodes from CSV' });
      expect(previewCsvMock).toHaveBeenCalledWith('/in/nodes.csv');
      expect(dialog).toHaveTextContent('nodes.csv');

      addCsvMock.mockResolvedValueOnce({ ...sampleView, focusNodeId: 'ns=1;i=1003' });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Add 1 node' }));
      await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
      expect(addCsvMock).toHaveBeenCalledWith('/in/nodes.csv');
      expect(screen.getByTestId('status-text')).toHaveTextContent('Added 1 node from nodes.csv');
      expect(screen.getByRole('treeitem', { name: 'Unit' })).toHaveAttribute(
        'aria-selected',
        'true',
      );
    });

    it('shows why the CSV file could not be chosen', async () => {
      renderInEnglish(<App />);
      await openFile();
      pickCsvMock.mockRejectedValueOnce(new Error('dialog failed'));
      fireEvent.click(menuItem('Add from CSV…'));
      expect(await screen.findByRole('alert')).toHaveTextContent('dialog failed');
      expect(screen.queryByRole('dialog')).toBeNull();
    });

    it('keeps the dialog open to show why reading or adding failed', async () => {
      renderInEnglish(<App />);
      await openFile();
      pickCsvMock.mockResolvedValueOnce('/in/broken.csv');
      previewCsvMock.mockRejectedValueOnce({
        code: 'csvMissingColumn',
        column: 'BrowseName',
        message: 'The CSV file has no BrowseName column',
      });
      fireEvent.click(menuItem('Add from CSV…'));
      const dialog = await screen.findByRole('dialog', { name: 'Add nodes from CSV' });
      expect(within(dialog).getByRole('alert')).toHaveTextContent(
        'The CSV file has no BrowseName column',
      );

      // 別のファイルを選び直す。やめたら今の表示のまま
      pickCsvMock.mockResolvedValueOnce(null);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Choose another file…' }));
      await waitFor(() => expect(pickCsvMock).toHaveBeenCalledTimes(2));
      expect(within(dialog).getByRole('alert')).toBeInTheDocument();

      pickCsvMock.mockResolvedValueOnce('/in/nodes.csv');
      previewCsvMock.mockResolvedValueOnce(rows);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Choose another file…' }));
      expect(await within(dialog).findByRole('table')).toBeInTheDocument();
      expect(within(dialog).queryByRole('alert')).toBeNull();

      addCsvMock.mockRejectedValueOnce({
        code: 'noNodesToAdd',
        message: 'No row of the CSV file can be added',
      });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Add 1 node' }));
      expect(await within(dialog).findByRole('alert')).toHaveTextContent(
        'No row of the CSV file can be added',
      );
      fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
      expect(screen.queryByRole('dialog')).toBeNull();
    });
  });

  describe('ModelCompiler NodeId CSV', () => {
    const plan = {
      assigned: [{ symbolicName: 'SampleDevice_Unit', from: 'ns=1;i=1003', to: 'ns=1;i=7' }],
      unmatched: [],
      ambiguous: [],
      conflicts: [],
      invalidLines: [],
    };

    it('exports the NodeIds next to the opened file', async () => {
      renderInEnglish(<App />);
      expect(menuItem('Export NodeId CSV…')).toBeDisabled();
      await openFile();

      // 選ぶのをやめたら何も書き出さない
      pickExportMock.mockResolvedValueOnce(null);
      fireEvent.click(menuItem('Export NodeId CSV…'));
      await waitFor(() => expect(pickExportMock).toHaveBeenCalledTimes(1));
      expect(exportNodeIdsMock).not.toHaveBeenCalled();

      pickExportMock.mockResolvedValueOnce('/out/model.NodeIds.csv');
      exportNodeIdsMock.mockResolvedValueOnce(undefined);
      fireEvent.click(menuItem('Export NodeId CSV…'));
      await waitFor(() =>
        expect(screen.getByTestId('status-text')).toHaveTextContent(
          'Exported to model.NodeIds.csv',
        ),
      );
      expect(pickExportMock).toHaveBeenLastCalledWith('csv', '/models/model.NodeIds.csv');
      expect(exportNodeIdsMock).toHaveBeenCalledWith('/out/model.NodeIds.csv');

      pickExportMock.mockResolvedValueOnce('/out/model.NodeIds.csv');
      exportNodeIdsMock.mockRejectedValueOnce(new Error('disk full'));
      fireEvent.click(menuItem('Export NodeId CSV…'));
      expect(await screen.findByRole('alert')).toHaveTextContent('disk full');
    });

    it('names the CSV of a new NodeSet NodeIds.csv', async () => {
      renderInEnglish(<App />);
      await createNew();
      pickExportMock.mockResolvedValueOnce(null);
      fireEvent.click(menuItem('Export NodeId CSV…'));
      await waitFor(() => expect(pickExportMock).toHaveBeenCalledWith('csv', 'NodeIds.csv'));
    });

    it('previews the CSV and changes the NodeIds', async () => {
      renderInEnglish(<App />);
      expect(menuItem('Assign NodeIds from CSV…')).toBeDisabled();
      await openFile();

      pickCsvMock.mockResolvedValueOnce(null);
      fireEvent.click(menuItem('Assign NodeIds from CSV…'));
      await waitFor(() => expect(pickCsvMock).toHaveBeenCalledTimes(1));
      expect(screen.queryByRole('dialog')).toBeNull();

      pickCsvMock.mockResolvedValueOnce('/in/ids.csv');
      previewNodeIdsMock.mockResolvedValueOnce(plan);
      fireEvent.click(menuItem('Assign NodeIds from CSV…'));
      const dialog = await screen.findByRole('dialog', { name: 'Assign NodeIds from CSV' });
      expect(previewNodeIdsMock).toHaveBeenCalledWith('/in/ids.csv');
      expect(dialog).toHaveTextContent('ids.csv');

      assignNodeIdsMock.mockRejectedValueOnce({
        code: 'noNodeIdsToAssign',
        message: 'No node of the CSV file needs a new NodeId',
      });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Change 1 NodeId' }));
      expect(await within(dialog).findByRole('alert')).toHaveTextContent(
        'No node of the CSV file needs a new NodeId',
      );

      assignNodeIdsMock.mockResolvedValueOnce(sampleView);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Change 1 NodeId' }));
      await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
      expect(assignNodeIdsMock).toHaveBeenLastCalledWith('/in/ids.csv');
      expect(screen.getByTestId('status-text')).toHaveTextContent(
        'Changed 1 NodeId to match ids.csv',
      );
    });

    it('shows why the CSV could not be chosen or read', async () => {
      renderInEnglish(<App />);
      await openFile();
      pickCsvMock.mockRejectedValueOnce(new Error('dialog failed'));
      fireEvent.click(menuItem('Assign NodeIds from CSV…'));
      expect(await screen.findByRole('alert')).toHaveTextContent('dialog failed');
      expect(screen.queryByRole('dialog')).toBeNull();

      pickCsvMock.mockResolvedValueOnce('/in/missing.csv');
      previewNodeIdsMock.mockRejectedValueOnce(new Error('cannot read'));
      fireEvent.click(menuItem('Assign NodeIds from CSV…'));
      const dialog = await screen.findByRole('dialog', { name: 'Assign NodeIds from CSV' });
      expect(within(dialog).getByRole('alert')).toHaveTextContent('cannot read');

      pickCsvMock.mockResolvedValueOnce('/in/ids.csv');
      previewNodeIdsMock.mockResolvedValueOnce(plan);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Choose another file…' }));
      expect(await within(dialog).findByRole('table')).toBeInTheDocument();
      expect(within(dialog).queryByRole('alert')).toBeNull();
      fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
      expect(screen.queryByRole('dialog')).toBeNull();
    });
  });

  describe('comparing with another NodeSet', () => {
    const comparison = {
      name: 'old.xml',
      nodes: [
        {
          kind: 'changed' as const,
          nodeId: 'ns=1;i=1003',
          nodeClass: 'Variable' as const,
          browseName: '1:Unit',
          changes: [{ attribute: 'Description', after: 'Engineering unit' }],
        },
      ],
    };

    it('lists the differences and selects a changed node', async () => {
      renderInEnglish(<App />);
      expect(menuItem('Compare…')).toBeDisabled();
      await openFile();

      // 選ぶのをやめたら何もしない
      pickMock.mockResolvedValueOnce(null);
      fireEvent.click(menuItem('Compare…'));
      await waitFor(() => expect(pickMock).toHaveBeenCalledTimes(2));
      expect(compareMock).not.toHaveBeenCalled();

      pickMock.mockResolvedValueOnce('/models/old.xml');
      compareMock.mockResolvedValueOnce(comparison);
      fireEvent.click(menuItem('Compare…'));
      const pane = await screen.findByRole('region', { name: 'Differences from old.xml' });
      expect(compareMock).toHaveBeenCalledWith('/models/old.xml');
      expect(screen.getByTestId('status-text')).toHaveTextContent(
        'Compared with old.xml: 1 node differs',
      );

      fireEvent.click(within(pane).getByRole('button', { name: 'ns=1;i=1003' }));
      expect(screen.getByRole('treeitem', { name: 'Unit' })).toHaveAttribute(
        'aria-selected',
        'true',
      );

      // 編集した後に、同じファイルともう一度比べる
      compareMock.mockResolvedValueOnce({ name: 'old.xml', nodes: [] });
      fireEvent.click(within(pane).getByRole('button', { name: 'Compare again' }));
      expect(await within(pane).findByText('No differences.')).toBeInTheDocument();
      expect(compareMock).toHaveBeenLastCalledWith('/models/old.xml');
      expect(screen.getByTestId('status-text')).toHaveTextContent(
        'Compared with old.xml: no differences',
      );

      fireEvent.click(within(pane).getByRole('button', { name: 'Close' }));
      expect(screen.queryByRole('region', { name: 'Differences from old.xml' })).toBeNull();
    });

    it('shows why the comparison failed', async () => {
      renderInEnglish(<App />);
      await openFile();
      pickMock.mockRejectedValueOnce(new Error('dialog failed'));
      fireEvent.click(menuItem('Compare…'));
      expect(await screen.findByRole('alert')).toHaveTextContent('dialog failed');

      pickMock.mockResolvedValueOnce('/models/broken.xml');
      compareMock.mockRejectedValueOnce({
        code: 'malformedXml',
        detail: 'bad tag',
        message: 'Malformed XML: bad tag',
      });
      fireEvent.click(menuItem('Compare…'));
      expect(await screen.findByRole('alert')).toHaveTextContent('bad tag');
      expect(screen.queryByRole('region', { name: /Differences from/ })).toBeNull();
    });

    it('drops the comparison when another NodeSet is opened', async () => {
      renderInEnglish(<App />);
      await openFile();
      pickMock.mockResolvedValueOnce('/models/old.xml');
      compareMock.mockResolvedValueOnce(comparison);
      fireEvent.click(menuItem('Compare…'));
      await screen.findByRole('region', { name: 'Differences from old.xml' });

      await openFile('/models/other.xml');
      expect(screen.queryByRole('region', { name: 'Differences from old.xml' })).toBeNull();
    });
  });

  describe('new NodeSet', () => {
    it('creates an untitled NodeSet with the given namespace URI', async () => {
      renderInEnglish(<App />);
      await createNew('  urn:example:boiler ');

      expect(createMock).toHaveBeenCalledWith('urn:example:boiler');
      expect(screen.getByTestId('file-name')).toHaveTextContent('Untitled');
      expect(screen.getByTestId('status-text')).toHaveTextContent('Created a new NodeSet');
      expect(screen.getByText('No nodes')).toBeInTheDocument();
      expect(menuItem('Save')).toBeDisabled();
      expect(menuItem('Save As…')).toBeEnabled();
    });

    it('closes the dialog without creating when cancelled', async () => {
      renderInEnglish(<App />);
      fireEvent.click(menuItem('New…'));
      fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));

      expect(screen.queryByRole('dialog')).toBeNull();
      expect(createMock).not.toHaveBeenCalled();
      expect(screen.getByText(messages.en.emptyState)).toBeInTheDocument();
    });

    it('keeps the dialog open and shows why creation failed', async () => {
      renderInEnglish(<App />);
      createMock.mockRejectedValueOnce('The namespace URI is empty');
      fireEvent.click(menuItem('New…'));
      const dialog = screen.getByRole('dialog', { name: 'New NodeSet' });
      fireEvent.change(within(dialog).getByLabelText('Namespace URI'), {
        target: { value: 'x' },
      });
      fireEvent.click(within(dialog).getByRole('button', { name: 'Create' }));

      expect(await within(dialog).findByRole('alert')).toHaveTextContent(
        'The namespace URI is empty',
      );
      expect(screen.getByRole('dialog')).toBeInTheDocument();
    });

    it('shows why creation failed in the display language', async () => {
      renderInJapanese(<App />);
      createMock.mockRejectedValueOnce({
        code: 'reservedNamespaceUri',
        uri: 'http://opcfoundation.org/UA/',
        message: 'http://opcfoundation.org/UA/ is the namespace of the OPC UA base model',
      });
      fireEvent.click(menuItem('新規作成…'));
      const dialog = screen.getByRole('dialog', { name: '新しい NodeSet' });
      fireEvent.change(within(dialog).getByLabelText('名前空間 URI'), {
        target: { value: 'http://opcfoundation.org/UA/' },
      });
      fireEvent.click(within(dialog).getByRole('button', { name: '作成' }));

      expect(await within(dialog).findByRole('alert')).toHaveTextContent(
        'http://opcfoundation.org/UA/ は OPC UA の基本モデルの名前空間のため使えません',
      );
    });

    it('asks before discarding unsaved changes', async () => {
      renderInEnglish(<App />);
      await openAndEdit();

      confirmMock.mockResolvedValueOnce(false);
      fireEvent.click(menuItem('New…'));
      await waitFor(() =>
        expect(confirmMock).toHaveBeenCalledWith(messages.en.discardDialog('model.xml')),
      );
      expect(screen.queryByRole('dialog')).toBeNull();

      confirmMock.mockResolvedValueOnce(true);
      fireEvent.click(menuItem('New…'));
      expect(await screen.findByRole('dialog', { name: 'New NodeSet' })).toBeInTheDocument();
    });

    it('shows an error when the confirmation cannot be shown', async () => {
      renderInEnglish(<App />);
      await openAndEdit();

      confirmMock.mockRejectedValueOnce(new Error('dialog unavailable'));
      fireEvent.click(menuItem('New…'));

      expect(await screen.findByRole('alert')).toHaveTextContent('dialog unavailable');
      expect(screen.queryByRole('dialog')).toBeNull();
    });

    it('asks where to save an untitled NodeSet', async () => {
      renderInEnglish(<App />);
      await createNew();
      applyMock.mockResolvedValueOnce({
        ...emptyView,
        overview: { ...sampleOverview, namespaceUris: ['urn:example:boiler'] },
        dirty: true,
        canUndo: true,
      });
      addTopLevel('1:Boiler');
      await screen.findByLabelText('Unsaved changes');
      expect(confirmMock).not.toHaveBeenCalled();

      pickSaveMock.mockResolvedValueOnce('/models/boiler.xml');
      saveAsMock.mockResolvedValueOnce({ ...sampleView, dirty: false });
      fireEvent.click(menuItem('Save'));

      await waitFor(() => expect(saveAsMock).toHaveBeenCalledWith('/models/boiler.xml'));
      expect(pickSaveMock).toHaveBeenCalledWith(undefined);
      expect(saveMock).not.toHaveBeenCalled();
      expect(screen.getByTestId('file-name')).toHaveTextContent('boiler.xml');
    });

    it('names an untitled NodeSet in the close confirmation', async () => {
      renderInEnglish(<App />);
      await createNew();
      applyMock.mockResolvedValueOnce({
        ...emptyView,
        dirty: true,
        canUndo: true,
      });
      addTopLevel('1:Boiler');
      await screen.findByLabelText('Unsaved changes');

      confirmMock.mockResolvedValueOnce(false);
      await expect(closeHandler()()).resolves.toBe(false);
      expect(confirmMock).toHaveBeenCalledWith(messages.en.quitDialog('Untitled'));
    });
  });

  it('adds a top-level node and selects it', async () => {
    renderInEnglish(<App />);
    await openFile();

    applyMock.mockResolvedValueOnce({
      ...sampleView,
      canUndo: true,
      focusNodeId: 'ns=1;i=2000',
    });
    const form = screen.getByRole('form', { name: 'Add node' });
    fireEvent.change(within(form).getByLabelText('NodeClass'), {
      target: { value: 'ObjectType' },
    });
    fireEvent.change(within(form).getByLabelText('BrowseName'), {
      target: { value: '1:BoilerType' },
    });
    fireEvent.click(within(form).getByRole('button', { name: 'Add node' }));

    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'addTopLevelNode',
        nodeClass: 'ObjectType',
        browseName: '1:BoilerType',
      }),
    );
    expect(await screen.findByRole('heading', { level: 2, name: 'Reset' })).toBeInTheDocument();
  });

  it('updates the attributes of the selected variable', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('Temperature');

    applyMock.mockResolvedValueOnce({
      ...sampleView,
      canUndo: true,
      focusNodeId: 'ns=1;i=1002',
    });
    const form = screen.getByRole('form', { name: 'Variable attributes' });
    expect(within(form).getByLabelText('Value')).toHaveValue('21.5');
    fireEvent.change(within(form).getByLabelText('Value'), {
      target: { value: '22' },
    });
    fireEvent.click(within(form).getByRole('button', { name: 'Apply' }));

    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'updateVariable',
        nodeId: 'ns=1;i=1002',
        dataType: 'Double',
        valueRank: -1,
        accessLevel: 3,
        userAccessLevel: 1,
        historizing: false,
        value: { kind: 'scalar', text: '22' },
      }),
    );
  });

  it('edits the arguments of the selected method', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('Reset');

    applyMock.mockResolvedValueOnce({
      ...sampleView,
      canUndo: true,
      focusNodeId: 'ns=1;i=2000',
    });
    const input = screen.getByRole('form', { name: 'InputArguments' });
    expect(within(input).getByLabelText('DataType 1')).toHaveValue('Int32');
    fireEvent.change(within(input).getByLabelText('Name 1'), {
      target: { value: 'Timeout' },
    });
    fireEvent.click(within(input).getByRole('button', { name: 'Apply' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'updateMethodArguments',
        nodeId: 'ns=1;i=2000',
        direction: 'input',
        arguments: [{ name: 'Timeout', dataType: 'Int32', valueRank: -1 }],
      }),
    );

    const output = screen.getByRole('form', { name: 'OutputArguments' });
    expect(within(output).getByText('No arguments')).toBeInTheDocument();
    select('SampleDevice');
    expect(screen.queryByRole('form', { name: 'InputArguments' })).toBeNull();
  });

  it('edits the definition of the selected data type', async () => {
    renderInEnglish(<App />);
    const modeEnum: UANode = {
      nodeClass: 'DataType',
      nodeId: 'ns=1;i=3100',
      browseName: '1:ModeEnum',
      displayName: { text: 'ModeEnum' },
      references: [{ referenceType: 'HasSubtype', isForward: false, target: 'i=29' }],
      isAbstract: false,
      definition: {
        name: '1:ModeEnum',
        isUnion: false,
        isOptionSet: false,
        fields: [
          {
            name: 'Auto',
            dataType: 'i=24',
            valueRank: -1,
            maxStringLength: 0,
            value: 0,
            isOptional: false,
            allowSubTypes: false,
          },
        ],
      },
    };
    const withEnum: EditorView = {
      ...sampleView,
      overview: {
        ...sampleOverview,
        nodes: [...sampleOverview.nodes, modeEnum],
        tree: [...sampleOverview.tree, { index: 4, children: [] }],
        definitionKinds: [null, null, null, null, 'enumeration'],
      },
    };
    await openFile('/models/model.xml', withEnum);
    select('ModeEnum');

    applyMock.mockResolvedValueOnce({ ...withEnum, canUndo: true, focusNodeId: 'ns=1;i=3100' });
    const form = screen.getByRole('form', { name: 'Definition (Enumeration)' });
    fireEvent.change(within(form).getByLabelText('Name 1'), { target: { value: 'Automatic' } });
    fireEvent.click(within(form).getByRole('button', { name: 'Apply' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'updateDataTypeDefinition',
        nodeId: 'ns=1;i=3100',
        fields: [{ ...modeEnum.definition!.fields[0], name: 'Automatic' }],
      }),
    );

    select('SampleDevice');
    expect(screen.queryByRole('form', { name: /^Definition/ })).toBeNull();
  });

  it('changes the ModellingRule of instance declarations only', async () => {
    renderInEnglish(<App />);
    const withDeclaration: EditorView = {
      ...sampleView,
      overview: {
        ...sampleOverview,
        instanceDeclarations: [null, { modellingRule: 'Mandatory' }, null, null],
      },
    };
    await openFile('/models/model.xml', withDeclaration);
    select('Temperature');

    applyMock.mockResolvedValueOnce({ ...withDeclaration, canUndo: true });
    const rule = screen.getByLabelText('ModellingRule');
    expect(rule).toHaveValue('Mandatory');
    fireEvent.change(rule, { target: { value: '' } });
    fireEvent.click(within(rule.closest('form')!).getByRole('button', { name: 'Apply' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'setModellingRule',
        nodeId: 'ns=1;i=1002',
      }),
    );

    applyMock.mockResolvedValueOnce({ ...withDeclaration, canUndo: true });
    fireEvent.change(screen.getByLabelText('ModellingRule'), { target: { value: 'Optional' } });
    fireEvent.click(
      within(screen.getByLabelText('ModellingRule').closest('form')!).getByRole('button', {
        name: 'Apply',
      }),
    );
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'setModellingRule',
        nodeId: 'ns=1;i=1002',
        rule: 'Optional',
      }),
    );

    select('SampleDevice');
    expect(screen.queryByLabelText('ModellingRule')).toBeNull();
  });

  it('edits the attributes of types', async () => {
    renderInEnglish(<App />);
    const withType: EditorView = {
      ...sampleView,
      overview: {
        ...sampleOverview,
        nodes: [...sampleOverview.nodes, boilerType],
        tree: [...sampleOverview.tree, { index: 4, children: [] }],
      },
    };
    await openFile('/models/model.xml', withType);
    select('BoilerType');

    applyMock.mockResolvedValueOnce({ ...withType, canUndo: true });
    const form = screen.getByRole('form', { name: 'Type attributes' });
    fireEvent.click(within(form).getByLabelText('IsAbstract'));
    fireEvent.click(within(form).getByRole('button', { name: 'Apply' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'updateTypeAttributes',
        nodeId: 'ns=1;i=3001',
        isAbstract: true,
      }),
    );

    select('SampleDevice');
    expect(screen.queryByRole('form', { name: 'Type attributes' })).toBeNull();
  });

  it('edits the EventNotifier of objects and the Executable attribute of methods', async () => {
    renderInEnglish(<App />);
    await openFile('/models/model.xml');
    select('SampleDevice');
    applyMock.mockResolvedValueOnce({ ...sampleView, canUndo: true });
    const notifier = screen.getByRole('form', { name: 'EventNotifier' });
    fireEvent.click(within(notifier).getByLabelText('SubscribeToEvents'));
    fireEvent.click(within(notifier).getByRole('button', { name: 'Apply' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'setEventNotifier',
        nodeId: 'ns=1;i=1001',
        eventNotifier: 1,
      }),
    );
    expect(screen.queryByRole('form', { name: 'Method attributes' })).toBeNull();

    select('Reset');
    applyMock.mockResolvedValueOnce({ ...sampleView, canUndo: true });
    const method = screen.getByRole('form', { name: 'Method attributes' });
    fireEvent.click(within(method).getByLabelText('Executable'));
    fireEvent.click(within(method).getByRole('button', { name: 'Apply' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'setExecutable',
        nodeId: 'ns=1;i=2000',
        executable: false,
      }),
    );
    expect(screen.queryByRole('form', { name: 'EventNotifier' })).toBeNull();
  });

  it('edits the SymbolicName, ReleaseStatus and translations of a node', async () => {
    renderInEnglish(<App />);
    await openFile('/models/model.xml');
    select('SampleDevice');
    applyMock.mockResolvedValueOnce({ ...sampleView, canUndo: true });
    const form = screen.getByRole('form', { name: 'More attributes' });
    fireEvent.change(within(form).getByLabelText('ReleaseStatus'), { target: { value: 'Draft' } });
    fireEvent.click(within(form).getByRole('button', { name: 'Apply' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'updateNodeMetadata',
        nodeId: 'ns=1;i=1001',
        symbolicName: undefined,
        releaseStatus: 'Draft',
        categories: [],
        documentation: undefined,
        displayNames: [],
        descriptions: [],
      }),
    );
  });

  it('adds states and transitions to a state machine type', async () => {
    renderInEnglish(<App />);
    const machine = {
      states: [{ nodeId: 'ns=1;i=5', browseName: '1:Idle', number: 1, initial: true }],
      transitions: [],
    };
    const withMachine: EditorView = {
      ...sampleView,
      overview: { ...sampleOverview, stateMachines: [machine, null, null, null] },
    };
    await openFile('/models/model.xml', withMachine);
    select('SampleDevice');
    applyMock.mockResolvedValue({ ...withMachine, canUndo: true });
    const state = screen.getByRole('form', { name: 'Add state' });
    fireEvent.change(within(state).getByLabelText('BrowseName'), { target: { value: '1:Run' } });
    fireEvent.click(within(state).getByRole('button', { name: 'Add state' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'addState',
        nodeId: 'ns=1;i=1001',
        browseName: '1:Run',
        initial: false,
      }),
    );
    const transition = await screen.findByRole('form', { name: 'Add transition' });
    fireEvent.change(within(transition).getByLabelText('BrowseName'), {
      target: { value: '1:Loop' },
    });
    fireEvent.click(within(transition).getByRole('button', { name: 'Add transition' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'addTransition',
        nodeId: 'ns=1;i=1001',
        browseName: '1:Loop',
        from: 'ns=1;i=5',
        to: 'ns=1;i=5',
      }),
    );
  });

  it('records the design notes of a node', async () => {
    renderInEnglish(<App />);
    await openFile('/models/model.xml', {
      ...sampleView,
      overview: { ...sampleOverview, designNotes: [{ owner: 'PLC 1' }, null, null, null] },
    });
    select('SampleDevice');
    applyMock.mockResolvedValueOnce({ ...sampleView, canUndo: true });
    const form = screen.getByRole('form', { name: 'Design notes' });
    expect(within(form).getByLabelText('Owner')).toHaveValue('PLC 1');
    fireEvent.change(within(form).getByLabelText('Update cycle'), { target: { value: '1 s' } });
    fireEvent.click(within(form).getByRole('button', { name: 'Apply' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'setDesignNotes',
        nodeId: 'ns=1;i=1001',
        owner: 'PLC 1',
        updateCycle: '1 s',
      }),
    );
  });

  it('edits the access attributes of a node', async () => {
    renderInEnglish(<App />);
    await openFile('/models/model.xml');
    select('SampleDevice');
    applyMock.mockResolvedValueOnce({ ...sampleView, canUndo: true });
    const form = screen.getByRole('form', { name: 'Access and permissions' });
    fireEvent.change(within(form).getByLabelText('WriteMask'), { target: { value: '64' } });
    fireEvent.click(within(form).getByRole('button', { name: 'Apply' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'updateAccess',
        nodeId: 'ns=1;i=1001',
        writeMask: 64,
        userWriteMask: 0,
        accessRestrictions: undefined,
        minimumSamplingInterval: undefined,
        rolePermissions: [],
      }),
    );
  });

  it('sets the supertype of new types and changes it later', async () => {
    renderInEnglish(<App />);
    const withType: EditorView = {
      ...sampleView,
      overview: {
        ...sampleOverview,
        nodes: [...sampleOverview.nodes, boilerType],
        tree: [...sampleOverview.tree, { index: 4, children: [] }],
      },
    };
    await openFile('/models/model.xml', withType);

    applyMock.mockResolvedValueOnce({ ...withType, canUndo: true });
    const addForm = screen.getByRole('form', { name: 'Add node' });
    fireEvent.change(within(addForm).getByLabelText('NodeClass'), {
      target: { value: 'ObjectType' },
    });
    fireEvent.change(within(addForm).getByLabelText('Supertype'), {
      target: { value: 'i=2041' },
    });
    fireEvent.change(within(addForm).getByLabelText('BrowseName'), {
      target: { value: '1:OverheatEventType' },
    });
    fireEvent.click(within(addForm).getByRole('button', { name: 'Add node' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'addTopLevelNode',
        nodeClass: 'ObjectType',
        browseName: '1:OverheatEventType',
        supertype: 'i=2041',
      }),
    );

    select('BoilerType');
    applyMock.mockResolvedValueOnce({ ...withType, canUndo: true });
    const form = screen.getByRole('form', { name: 'Supertype' });
    fireEvent.change(within(form).getByLabelText('Supertype'), { target: { value: 'i=2041' } });
    fireEvent.click(within(form).getByRole('button', { name: 'Apply' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'changeSupertype',
        nodeId: 'ns=1;i=3001',
        supertype: 'i=2041',
      }),
    );

    select('SampleDevice');
    expect(screen.queryByRole('form', { name: 'Supertype' })).toBeNull();
  });

  it('edits the engineering units and ranges of analog variables', async () => {
    const celsius = {
      namespaceUri: 'http://www.opcfoundation.org/UA/units/un/cefact',
      unitId: 4408652,
      displayName: { locale: 'en', text: '°C' },
      description: { locale: 'en', text: 'degree Celsius' },
    };
    unitsMock.mockResolvedValue([celsius]);
    const analog: EditorView = {
      ...sampleView,
      overview: {
        ...sampleOverview,
        analogItems: [null, { euRange: { low: 0, high: 100 } }, null, null],
      },
    };
    renderInEnglish(<App />);
    await openFile('/models/model.xml', analog);
    select('SampleDevice');
    expect(screen.queryByRole('form', { name: 'Analog item properties' })).toBeNull();
    expect(unitsMock).not.toHaveBeenCalled();

    select('Temperature');
    const form = await screen.findByRole('form', { name: 'Analog item properties' });
    await waitFor(() =>
      expect(within(form).getByRole('option', { name: '°C — degree Celsius' })).toBeInTheDocument(),
    );
    applyMock.mockResolvedValueOnce({ ...analog, canUndo: true });
    fireEvent.change(within(form).getByLabelText('EngineeringUnits'), {
      target: { value: 'http://www.opcfoundation.org/UA/units/un/cefact|4408652' },
    });
    fireEvent.click(within(form).getByRole('button', { name: 'Apply' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'updateAnalogProperties',
        nodeId: 'ns=1;i=1002',
        engineeringUnits: celsius,
        euRange: { low: 0, high: 100 },
      }),
    );
  });

  describe('types', () => {
    const withType: EditorView = {
      ...sampleView,
      overview: {
        ...sampleOverview,
        nodes: [...sampleOverview.nodes, boilerType],
        tree: [...sampleOverview.tree, { index: 4, children: [] }],
      },
    };

    it('shows the members a type inherits and selects them', async () => {
      inheritedMock.mockResolvedValue([
        {
          browseName: '1:Temperature',
          displayName: 'Temperature',
          nodeClass: 'Variable',
          referenceType: 'HasComponent',
          declaredBy: 'ns=1;i=9',
          declaredByLabel: 'HeaterType',
          nodeId: 'ns=1;i=1002',
        },
      ]);
      renderInEnglish(<App />);
      await openFile('/models/model.xml', withType);
      select('SampleDevice');
      expect(screen.queryByRole('heading', { name: 'Inherited members' })).toBeNull();
      expect(inheritedMock).not.toHaveBeenCalled();

      select('BoilerType');
      expect(screen.getByText('Loading inherited members…')).toBeInTheDocument();
      const table = await screen.findByRole('table', { name: 'Inherited members' });
      expect(inheritedMock).toHaveBeenCalledWith('ns=1;i=3001');
      fireEvent.click(within(table).getByRole('button', { name: 'Select 1:Temperature' }));
      expect(detailsHeading()).toHaveTextContent('Temperature');
    });

    it('adds optional members of the type to an instance', async () => {
      availableMembersMock.mockResolvedValue([
        {
          browseName: '1:Flow',
          displayName: 'Flow',
          nodeClass: 'Variable',
          modellingRule: 'Optional',
          declaredByLabel: 'PumpType',
        },
      ]);
      renderInEnglish(<App />);
      await openFile('/models/model.xml', withType);
      select('BoilerType');
      expect(screen.queryByRole('form', { name: 'Add members of the type' })).toBeNull();

      select('SampleDevice');
      const form = await screen.findByRole('form', { name: 'Add members of the type' });
      expect(availableMembersMock).toHaveBeenCalledWith('ns=1;i=1001');
      applyMock.mockResolvedValueOnce({ ...withType, canUndo: true });
      fireEvent.click(within(form).getByRole('checkbox', { name: '1:Flow' }));
      fireEvent.click(within(form).getByRole('button', { name: 'Add members' }));
      await waitFor(() =>
        expect(applyMock).toHaveBeenCalledWith({
          type: 'addTypeMembers',
          nodeId: 'ns=1;i=1001',
          members: [{ declaration: '1:Flow' }],
        }),
      );
    });

    it('reports when the members of the type cannot be loaded', async () => {
      availableMembersMock.mockRejectedValue({ code: 'noDocument', message: 'No NodeSet is open' });
      renderInEnglish(<App />);
      await openFile('/models/model.xml', withType);
      select('SampleDevice');
      expect(
        await screen.findByText('Failed to load the members of the type: No NodeSet is open'),
      ).toBeInTheDocument();
    });

    it('reports when the inherited members cannot be loaded', async () => {
      inheritedMock.mockRejectedValue({ code: 'noDocument', message: 'No NodeSet is open' });
      renderInEnglish(<App />);
      await openFile('/models/model.xml', withType);
      select('BoilerType');
      expect(
        await screen.findByText('Failed to load inherited members: No NodeSet is open'),
      ).toBeInTheDocument();
    });

    it('switches the tree to the type hierarchy and back', async () => {
      hierarchyMock.mockResolvedValue([
        {
          nodeId: 'i=58',
          label: 'BaseObjectType',
          local: false,
          isAbstract: false,
          children: [
            {
              nodeId: 'ns=1;i=3001',
              label: 'BoilerType',
              nodeClass: 'ObjectType',
              local: true,
              isAbstract: false,
              children: [],
            },
          ],
        },
      ]);
      renderInEnglish(<App />);
      await openFile('/models/model.xml', withType);
      expect(hierarchyMock).not.toHaveBeenCalled();

      fireEvent.click(screen.getByRole('tab', { name: 'Type hierarchy' }));
      const tree = await screen.findByRole('tree', { name: 'Type hierarchy' });
      expect(screen.queryByRole('button', { name: 'Select SampleDevice' })).toBeNull();
      fireEvent.click(within(tree).getByRole('button', { name: 'Select BoilerType' }));
      expect(detailsHeading()).toHaveTextContent('BoilerType');

      fireEvent.click(screen.getByRole('tab', { name: 'Nodes' }));
      expect(screen.getByRole('button', { name: 'Select SampleDevice' })).toBeInTheDocument();
    });

    it('views a type of a reference NodeSet from the type hierarchy', async () => {
      hierarchyMock.mockResolvedValue([
        {
          nodeId: 'i=2041',
          label: 'BaseEventType',
          nodeClass: 'ObjectType',
          local: false,
          isAbstract: true,
          children: [],
        },
      ]);
      typeDetailsMock.mockResolvedValue({
        nodeId: 'i=2041',
        label: 'BaseEventType',
        browseName: 'BaseEventType',
        nodeClass: 'ObjectType',
        local: false,
        isAbstract: true,
        members: [],
      });
      renderInEnglish(<App />);
      await openFile('/models/model.xml', withType);
      fireEvent.click(screen.getByRole('tab', { name: 'Type hierarchy' }));
      await screen.findByRole('tree', { name: 'Type hierarchy' });
      expect(hierarchyMock).toHaveBeenLastCalledWith(false);
      fireEvent.click(screen.getByRole('checkbox', { name: 'Show types of reference NodeSets' }));
      await waitFor(() => expect(hierarchyMock).toHaveBeenLastCalledWith(true));

      fireEvent.click(await screen.findByRole('button', { name: 'View BaseEventType' }));
      const panel = await screen.findByRole('region', { name: 'BaseEventType' });
      expect(typeDetailsMock).toHaveBeenCalledWith('i=2041');
      fireEvent.click(within(panel).getByRole('button', { name: 'Close' }));
      expect(screen.queryByRole('region', { name: 'BaseEventType' })).toBeNull();

      // 型の内容を読めなかったとき
      typeDetailsMock.mockRejectedValue({ code: 'nodeNotFound', nodeId: 'i=2041', message: '' });
      fireEvent.click(screen.getByRole('button', { name: 'View BaseEventType' }));
      expect(await screen.findByText(/^Failed to load type: /)).toBeInTheDocument();
      // ノードの木に戻ると閉じる
      fireEvent.click(screen.getByRole('tab', { name: 'Nodes' }));
      expect(screen.queryByText(/^Failed to load type: /)).toBeNull();
    });

    it('reports when the type hierarchy cannot be loaded', async () => {
      hierarchyMock.mockRejectedValue({ code: 'noDocument', message: 'No NodeSet is open' });
      renderInEnglish(<App />);
      await openFile('/models/model.xml', withType);
      fireEvent.click(screen.getByRole('tab', { name: 'Type hierarchy' }));
      expect(
        await screen.findByText('Failed to load type hierarchy: No NodeSet is open'),
      ).toBeInTheDocument();
    });
  });

  it('has no variable form for other node classes', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('SampleDevice');
    expect(
      screen.queryByRole('form', {
        name: /^(Variable|VariableType) attributes$/,
      }),
    ).toBeNull();
  });

  it('adds instances of types from the NodeSet as children and at the top level', async () => {
    renderInEnglish(<App />);
    const withType: EditorView = {
      ...sampleView,
      overview: {
        ...sampleOverview,
        nodes: [...sampleOverview.nodes, boilerType],
      },
    };
    await openFile('/models/model.xml', withType);
    select('SampleDevice');

    applyMock.mockResolvedValue({ ...withType, canUndo: true });
    const addChild = screen.getByRole('form', { name: 'Add child' });
    fireEvent.change(within(addChild).getByLabelText('NodeClass'), {
      target: { value: 'Object' },
    });
    fireEvent.change(within(addChild).getByLabelText('TypeDefinition'), {
      target: { value: 'ns=1;i=3001' },
    });
    fireEvent.change(within(addChild).getByLabelText('Child BrowseName'), {
      target: { value: '1:Boiler1' },
    });
    fireEvent.click(within(addChild).getByRole('button', { name: 'Add child' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'instantiate',
        typeId: 'ns=1;i=3001',
        browseName: '1:Boiler1',
        parent: { nodeId: 'ns=1;i=1001', referenceType: 'HasComponent' },
      }),
    );

    const addNode = screen.getByRole('form', { name: 'Add node' });
    fireEvent.change(within(addNode).getByLabelText('TypeDefinition'), {
      target: { value: 'ns=1;i=3001' },
    });
    fireEvent.change(within(addNode).getByLabelText('BrowseName'), {
      target: { value: '1:Boiler2' },
    });
    fireEvent.click(within(addNode).getByRole('button', { name: 'Add node' }));
    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'instantiate',
        typeId: 'ns=1;i=3001',
        browseName: '1:Boiler2',
      }),
    );
  });

  it('adds a reference to the selected node', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('Reset');

    applyMock.mockResolvedValueOnce({
      ...sampleView,
      canUndo: true,
      focusNodeId: 'ns=1;i=2000',
    });
    const form = screen.getByRole('form', { name: 'Add reference' });
    fireEvent.change(within(form).getByLabelText('ReferenceType'), {
      target: { value: 'HasComponent' },
    });
    fireEvent.change(within(form).getByLabelText('Direction'), {
      target: { value: 'inverse' },
    });
    fireEvent.change(within(form).getByLabelText('Target'), {
      target: { value: 'ns=1;i=1001' },
    });
    fireEvent.click(within(form).getByRole('button', { name: 'Add reference' }));

    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'addReference',
        nodeId: 'ns=1;i=2000',
        referenceType: 'HasComponent',
        isForward: false,
        target: 'ns=1;i=1001',
      }),
    );
    await waitFor(() => expect(menuItem('Undo')).toBeEnabled());
  });

  it('removes a reference of the selected node', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('Temperature');

    applyMock.mockResolvedValueOnce({ ...sampleView, canUndo: true });
    fireEvent.click(
      screen.getByRole('button', {
        name: 'Remove the HasComponent reference to ns=1;i=1001',
      }),
    );

    await waitFor(() =>
      expect(applyMock).toHaveBeenCalledWith({
        type: 'deleteReference',
        nodeId: 'ns=1;i=1002',
        referenceType: 'HasComponent',
        isForward: false,
        target: 'ns=1;i=1001',
      }),
    );
    expect(confirmMock).not.toHaveBeenCalled();
  });

  it('keeps the node when deletion is cancelled', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('Reset');

    confirmMock.mockResolvedValueOnce(false);
    fireEvent.click(screen.getByRole('button', { name: 'Delete node' }));

    await waitFor(() => expect(confirmMock).toHaveBeenCalled());
    expect(applyMock).not.toHaveBeenCalled();
    expect(detailsHeading()).toHaveTextContent('Reset');
  });

  it('shows edit errors and keeps the current model', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('SampleDevice');

    applyMock.mockRejectedValueOnce('NodeId ns=1;i=1001 already exists');
    fireEvent.click(applyAttributesButton());

    expect(await screen.findByRole('alert')).toHaveTextContent('NodeId ns=1;i=1001 already exists');
    expect(detailsHeading()).toHaveTextContent('SampleDevice');
  });

  it('undoes and redoes with the menu', async () => {
    renderInEnglish(<App />);
    await openFile('/models/model.xml', { ...sampleView, canUndo: true });
    expect(menuItem('Undo')).toBeEnabled();
    expect(menuItem('Redo')).toBeDisabled();

    undoMock.mockResolvedValueOnce(viewWithoutReset({ canRedo: true }));
    fireEvent.click(menuItem('Undo'));
    await waitFor(() => expect(menuItem('Redo')).toBeEnabled());
    expect(screen.queryByRole('treeitem', { name: 'Reset' })).toBeNull();
    expect(menuItem('Undo')).toBeDisabled();

    redoMock.mockResolvedValueOnce({ ...sampleView, canUndo: true });
    fireEvent.click(menuItem('Redo'));
    expect(await screen.findByRole('treeitem', { name: 'Reset' })).toBeInTheDocument();
  });

  it('supports Cmd+Z and Shift+Cmd+Z outside text fields', async () => {
    renderInEnglish(<App />);
    await openFile('/models/model.xml', {
      ...sampleView,
      canUndo: true,
      canRedo: true,
    });
    undoMock.mockResolvedValue({ ...sampleView, canUndo: true, canRedo: true });
    redoMock.mockResolvedValue({ ...sampleView, canUndo: true, canRedo: true });

    fireEvent.keyDown(window, { key: 'z', metaKey: true });
    await waitFor(() => expect(undoMock).toHaveBeenCalledTimes(1));

    fireEvent.keyDown(window, { key: 'Z', metaKey: true, shiftKey: true });
    await waitFor(() => expect(redoMock).toHaveBeenCalledTimes(1));

    fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    await waitFor(() => expect(undoMock).toHaveBeenCalledTimes(2));

    // テキスト入力中はブラウザ標準の取り消しに任せる
    select('SampleDevice');
    fireEvent.keyDown(screen.getByLabelText('DisplayName'), {
      key: 'z',
      metaKey: true,
    });
    fireEvent.keyDown(window, { key: 'x', metaKey: true });
    fireEvent.keyDown(window, { key: 'z' });
    expect(undoMock).toHaveBeenCalledTimes(2);
  });

  it('does not edit the NodeSet behind an open dialog', async () => {
    renderInEnglish(<App />);
    await openFile('/models/model.xml', { ...sampleView, canUndo: true, dirty: true });
    select('Temperature');
    fireEvent.click(menuItem('Model info…'));
    const dialog = await screen.findByRole('dialog', { name: 'Model info' });
    const button = within(dialog).getByRole('button', { name: 'Cancel' });
    // macOS のメニューの「最近使ったファイル」も、ダイアログの背後では開かない
    openMock.mockClear();
    act(() => openRecentMock.mock.calls[0][0]('/models/other.xml'));
    expect(openMock).not.toHaveBeenCalled();
    expect(menuStateMock).toHaveBeenLastCalledWith(
      expect.objectContaining({ duplicate: false, open: false }),
    );
    for (const key of ['d', 'z', 's']) {
      fireEvent.keyDown(button, { key, metaKey: true });
    }
    fireEvent.keyDown(button, { key: 'Delete' });
    expect(applyMock).not.toHaveBeenCalled();
    expect(undoMock).not.toHaveBeenCalled();
    expect(saveMock).not.toHaveBeenCalled();
    expect(confirmMock).not.toHaveBeenCalled();

    fireEvent.click(button);
    undoMock.mockResolvedValueOnce(sampleView);
    fireEvent.keyDown(window, { key: 'z', metaKey: true });
    await waitFor(() => expect(undoMock).toHaveBeenCalledTimes(1));
  });

  it('ignores shortcuts when there is nothing to undo or redo', async () => {
    renderInEnglish(<App />);
    fireEvent.keyDown(window, { key: 'z', metaKey: true });
    await openFile();
    fireEvent.keyDown(window, { key: 'z', metaKey: true });
    fireEvent.keyDown(window, { key: 'z', metaKey: true, shiftKey: true });
    expect(undoMock).not.toHaveBeenCalled();
    expect(redoMock).not.toHaveBeenCalled();
    expect(menuItem('Undo')).toBeDisabled();
  });

  it('shows the reference graph of the selected node in the Graph tab', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('SampleDevice');
    expect(screen.getByRole('tab', { name: 'Attributes' })).toHaveAttribute(
      'aria-selected',
      'true',
    );

    let resolveGraph: (graph: ReferenceGraph) => void = () => {};
    graphMock.mockReturnValueOnce(new Promise((resolve) => (resolveGraph = resolve)));
    fireEvent.click(screen.getByRole('tab', { name: 'Graph' }));

    expect(screen.getByRole('tab', { name: 'Graph' })).toHaveAttribute('aria-selected', 'true');
    expect(screen.getByText('Loading graph…')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Apply' })).toBeNull();
    expect(graphMock).toHaveBeenCalledWith('ns=1;i=1001');

    resolveGraph(sampleGraph);
    expect(await screen.findByRole('button', { name: 'Graph Temperature' })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('tab', { name: 'Attributes' }));
    expect(applyAttributesButton()).toBeInTheDocument();
  });

  it('navigates to a node clicked in the graph', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('SampleDevice');
    graphMock.mockResolvedValueOnce(sampleGraph);
    fireEvent.click(screen.getByRole('tab', { name: 'Graph' }));

    graphMock.mockResolvedValueOnce({
      nodes: [
        {
          nodeId: 'ns=1;i=1002',
          label: 'Temperature',
          nodeClass: 'Variable',
          isCenter: true,
        },
      ],
      edges: [],
      omitted: 0,
    });
    fireEvent.click(await screen.findByRole('button', { name: 'Graph Temperature' }));

    await waitFor(() => expect(graphMock).toHaveBeenLastCalledWith('ns=1;i=1002'));
    expect(screen.getByRole('treeitem', { name: 'Temperature' })).toHaveAttribute(
      'aria-selected',
      'true',
    );
    expect(screen.getByRole('tab', { name: 'Graph' })).toHaveAttribute('aria-selected', 'true');
  });

  it('shows graph loading errors', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('SampleDevice');
    graphMock.mockRejectedValueOnce({
      code: 'nodeNotFound',
      nodeId: 'ns=1;i=1001',
      message: 'Node ns=1;i=1001 was not found',
    });
    fireEvent.click(screen.getByRole('tab', { name: 'Graph' }));

    expect(
      await screen.findByText('Failed to load graph: Node ns=1;i=1001 was not found'),
    ).toBeInTheDocument();
  });

  it('ignores graph responses for a previous selection', async () => {
    renderInEnglish(<App />);
    await openFile();
    select('SampleDevice');

    let resolveFirst: (graph: ReferenceGraph) => void = () => {};
    graphMock.mockReturnValueOnce(new Promise((resolve) => (resolveFirst = resolve)));
    fireEvent.click(screen.getByRole('tab', { name: 'Graph' }));

    let rejectSecond: (reason: unknown) => void = () => {};
    graphMock.mockReturnValueOnce(new Promise((_, reject) => (rejectSecond = reject)));
    select('Temperature');

    graphMock.mockResolvedValueOnce({
      nodes: [
        {
          nodeId: 'ns=1;i=2000',
          label: 'Reset',
          nodeClass: 'Method',
          isCenter: true,
        },
      ],
      edges: [],
      omitted: 0,
    });
    select('Reset');

    resolveFirst(sampleGraph);
    rejectSecond('stale failure');
    expect(await screen.findByRole('button', { name: 'Graph Reset' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Graph SampleDevice' })).toBeNull();
    expect(screen.queryByText(/stale failure/)).toBeNull();
  });
  describe('saving', () => {
    it('enables Save only when there are unsaved changes', async () => {
      renderInEnglish(<App />);
      expect(menuItem('Save')).toBeDisabled();
      expect(menuItem('Save As…')).toBeDisabled();

      await openFile();
      expect(screen.getByTestId('file-name')).toHaveTextContent('model.xml');
      expect(menuItem('Save')).toBeDisabled();
      expect(menuItem('Save As…')).toBeEnabled();
      expect(screen.queryByLabelText('Unsaved changes')).toBeNull();

      await openAndEdit();
      expect(menuItem('Save')).toBeEnabled();
    });

    it('saves to the opened file and clears the unsaved indicator', async () => {
      renderInEnglish(<App />);
      await openAndEdit();

      saveMock.mockResolvedValueOnce({ ...sampleView, canUndo: true });
      fireEvent.click(menuItem('Save'));

      await waitFor(() =>
        expect(screen.getByTestId('status-text')).toHaveTextContent('Saved model.xml'),
      );
      expect(saveMock).toHaveBeenCalledTimes(1);
      expect(confirmMock).not.toHaveBeenCalled();
      expect(screen.queryByLabelText('Unsaved changes')).toBeNull();
      expect(menuItem('Save')).toBeDisabled();
      expect(menuItem('Undo')).toBeEnabled();
    });

    it('keeps unapplied form input when saving', async () => {
      renderInEnglish(<App />);
      await openAndEdit();
      fireEvent.change(screen.getByLabelText('Description'), {
        target: { value: 'draft' },
      });

      saveMock.mockResolvedValueOnce(sampleView);
      fireEvent.click(menuItem('Save'));

      await waitFor(() => expect(screen.getByTestId('status-text')).toHaveTextContent('Saved'));
      expect(screen.getByLabelText('Description')).toHaveValue('draft');
    });

    it('saves to a new file with Save As…', async () => {
      renderInEnglish(<App />);
      await openFile();

      pickSaveMock.mockResolvedValueOnce('/models/copy.xml');
      saveAsMock.mockResolvedValueOnce(sampleView);
      fireEvent.click(menuItem('Save As…'));

      await waitFor(() =>
        expect(screen.getByTestId('status-text')).toHaveTextContent('Saved copy.xml'),
      );
      expect(pickSaveMock).toHaveBeenCalledWith('/models/model.xml');
      expect(saveAsMock).toHaveBeenCalledWith('/models/copy.xml');
      expect(screen.getByTestId('file-name')).toHaveTextContent('copy.xml');

      await openAndEditAgain();
      fireEvent.click(menuItem('Save As…'));
      await waitFor(() => expect(pickSaveMock).toHaveBeenLastCalledWith('/models/copy.xml'));
    });

    it('does nothing when Save As… is cancelled', async () => {
      renderInEnglish(<App />);
      await openFile();

      pickSaveMock.mockResolvedValueOnce(null);
      fireEvent.click(menuItem('Save As…'));

      await waitFor(() => expect(pickSaveMock).toHaveBeenCalled());
      expect(saveAsMock).not.toHaveBeenCalled();
      expect(screen.getByTestId('file-name')).toHaveTextContent('model.xml');
    });

    it('asks before saving a file whose unsupported content would be lost', async () => {
      renderInEnglish(<App />);
      await openAndEdit({ ...sampleView, droppedContent: ['Extensions'] });

      confirmMock.mockResolvedValueOnce(false);
      fireEvent.click(menuItem('Save'));
      await waitFor(() =>
        expect(confirmMock).toHaveBeenCalledWith(messages.en.dataLossDialog(['Extensions'])),
      );
      expect(saveMock).not.toHaveBeenCalled();
      expect(screen.getByLabelText('Unsaved changes')).toBeInTheDocument();

      confirmMock.mockResolvedValueOnce(true);
      saveMock.mockResolvedValueOnce(sampleView);
      fireEvent.click(menuItem('Save'));
      await waitFor(() => expect(saveMock).toHaveBeenCalledTimes(1));
    });

    it('shows save errors and keeps the unsaved indicator', async () => {
      renderInEnglish(<App />);
      await openAndEdit();

      saveMock.mockRejectedValueOnce('Failed to write /models/model.xml: Permission denied');
      fireEvent.click(menuItem('Save'));

      expect(await screen.findByRole('alert')).toHaveTextContent(
        'Failed to write /models/model.xml: Permission denied',
      );
      expect(screen.getByLabelText('Unsaved changes')).toBeInTheDocument();
    });

    it('supports Cmd+S and Shift+Cmd+S', async () => {
      renderInEnglish(<App />);
      await openFile();

      fireEvent.keyDown(window, { key: 's', metaKey: true });
      expect(saveMock).not.toHaveBeenCalled();

      await openAndEditAgain();
      saveMock.mockResolvedValueOnce(sampleView);
      fireEvent.keyDown(screen.getByDisplayValue('1:SampleDevice'), {
        key: 's',
        metaKey: true,
      });
      await waitFor(() => expect(saveMock).toHaveBeenCalledTimes(1));

      pickSaveMock.mockResolvedValueOnce(null);
      fireEvent.keyDown(window, { key: 'S', metaKey: true, shiftKey: true });
      await waitFor(() => expect(pickSaveMock).toHaveBeenCalledTimes(1));
    });

    it('asks before discarding unsaved changes when opening another file', async () => {
      renderInEnglish(<App />);
      await openAndEdit();

      confirmMock.mockResolvedValueOnce(false);
      fireEvent.click(menuItem('Open NodeSet…'));
      await waitFor(() =>
        expect(confirmMock).toHaveBeenCalledWith(messages.en.discardDialog('model.xml')),
      );
      expect(pickMock).toHaveBeenCalledTimes(1);

      confirmMock.mockResolvedValueOnce(true);
      await openFile('/models/other.xml');
      expect(screen.getByTestId('file-name')).toHaveTextContent('other.xml');
      expect(screen.queryByLabelText('Unsaved changes')).toBeNull();
    });
  });
  describe('closing the window', () => {
    it('closes without asking when there are no unsaved changes', async () => {
      renderInEnglish(<App />);
      await expect(closeHandler()()).resolves.toBe(true);

      await openFile();
      await expect(closeHandler()()).resolves.toBe(true);
      expect(confirmMock).not.toHaveBeenCalled();
    });

    it('asks before discarding unsaved changes', async () => {
      renderInEnglish(<App />);
      await openAndEdit();

      confirmMock.mockResolvedValueOnce(false);
      await expect(closeHandler()()).resolves.toBe(false);
      expect(confirmMock).toHaveBeenCalledWith(messages.en.quitDialog('model.xml'));

      confirmMock.mockResolvedValueOnce(true);
      await expect(closeHandler()()).resolves.toBe(true);
    });

    it('stops listening when unmounted', async () => {
      const { unmount } = renderInEnglish(<App />);
      await waitFor(() => expect(onCloseMock).toHaveBeenCalled());
      await Promise.resolve();
      unmount();
      expect(unlistenClose).toHaveBeenCalledTimes(1);
    });

    it('stops listening even if unmounted before registration finishes', async () => {
      let finish: (unlisten: () => void) => void = () => {};
      onCloseMock.mockReturnValueOnce(new Promise((resolve) => (finish = resolve)));
      const { unmount } = renderInEnglish(<App />);
      unmount();

      finish(unlistenClose);
      await waitFor(() => expect(unlistenClose).toHaveBeenCalledTimes(1));
    });

    it('keeps working when the close handler cannot be registered', async () => {
      onCloseMock.mockReset();
      onCloseMock.mockRejectedValueOnce(new Error('not running in Tauri'));
      renderInEnglish(<App />);
      await openFile();
      expect(screen.queryByRole('alert')).toBeNull();
    });
  });
  describe('language', () => {
    function renderApp() {
      return render(
        <I18nProvider>
          <App />
        </I18nProvider>,
      );
    }

    it('shows the UI and the menu bar in Japanese by default', async () => {
      renderApp();
      expect(menuItem('NodeSet を開く…')).toBeInTheDocument();
      expect(menuItem('保存')).toBeDisabled();
      expect(screen.getByTestId('status-text')).toHaveTextContent('準備完了');
      expect(screen.getByText('NodeSet2.xml ファイルを開いてください')).toBeInTheDocument();
      expect(screen.getByRole('combobox', { name: '言語' })).toHaveValue('ja');
      await waitFor(() => expect(menuLanguageMock).toHaveBeenCalledWith('ja'));
    });

    it('switches the UI and the menu bar to English and remembers it', async () => {
      renderApp();
      fireEvent.change(screen.getByRole('combobox', { name: '言語' }), {
        target: { value: 'en' },
      });

      expect(menuItem('Open NodeSet…')).toBeInTheDocument();
      expect(screen.getByRole('combobox', { name: 'Language' })).toHaveValue('en');
      expect(localStorage.getItem(LANGUAGE_STORAGE_KEY)).toBe('en');
      await waitFor(() => expect(menuLanguageMock).toHaveBeenLastCalledWith('en'));
    });

    it('offers each language in its own name', () => {
      renderApp();
      const options = within(screen.getByRole('combobox', { name: '言語' })).getAllByRole('option');
      expect(options.map((option) => option.textContent)).toEqual(['日本語', 'English']);
    });

    it('keeps working when the menu language cannot be changed', async () => {
      menuLanguageMock.mockRejectedValue(new Error('not running in Tauri'));
      renderApp();
      await waitFor(() => expect(menuLanguageMock).toHaveBeenCalled());
      expect(screen.queryByRole('alert')).toBeNull();
    });

    it('uses the current language for statuses, issues and dialogs', async () => {
      renderApp();
      pickMock.mockResolvedValueOnce('/models/model.xml');
      openMock.mockResolvedValueOnce({
        ...sampleView,
        overview: {
          ...sampleOverview,
          issues: [
            {
              kind: 'duplicateNodeId',
              nodeId: 'ns=1;i=1001',
              count: 2,
              message: 'NodeId ns=1;i=1001 is defined 2 times',
              severity: 'error',
            },
          ],
        },
      });
      fireEvent.click(menuItem('NodeSet を開く…'));
      await screen.findByRole('tree', { name: 'ノード' });

      expect(screen.getByTestId('status-text')).toHaveTextContent(
        'model.xml から 4 個のノードを読み込みました',
      );
      expect(screen.getByRole('region', { name: '検証の問題 (1)' })).toHaveTextContent(
        'NodeId ns=1;i=1001 が 2 回定義されています',
      );

      fireEvent.click(screen.getByRole('button', { name: 'Reset を選択' }));
      expect(screen.getByRole('tab', { name: '属性' })).toBeInTheDocument();
      confirmMock.mockResolvedValueOnce(false);
      fireEvent.click(screen.getByRole('button', { name: 'ノードを削除' }));
      await waitFor(() =>
        expect(confirmMock).toHaveBeenCalledWith(messages.ja.deleteDialog('Reset')),
      );
    });
  });
});
