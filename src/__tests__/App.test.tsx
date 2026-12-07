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
  getReferenceGraph,
  importNodes,
  loadReferenceNodeSet,
  onCloseRequested,
  onMenuAction,
  openImportSource,
  openNodeSet,
  openSampleNodeSet,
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
  undo,
} from '../services/tauriClient';
import { messages } from '../i18n/messages';
import { sampleGraph, sampleOverview, sampleView } from './fixtures';
import { boilerType, DI_URI, diReferences } from './typeFixtures';
import type { EditorView, ReferenceGraph, UANode } from '../types/nodeset';

vi.mock('../services/tauriClient', () => ({
  openNodeSet: vi.fn(),
  createNodeSet: vi.fn(),
  pickNodeSetFile: vi.fn(),
  applyEdit: vi.fn(),
  undo: vi.fn(),
  redo: vi.fn(),
  confirm: vi.fn(),
  setMenuLanguage: vi.fn(),
  getReferenceGraph: vi.fn(),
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
const openSampleMock = vi.mocked(openSampleNodeSet);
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
  fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
  await screen.findByLabelText('Unsaved changes');
}

async function openAndEdit(opened: EditorView = sampleView) {
  await openFile('/models/model.xml', opened);
  applyMock.mockResolvedValueOnce({ ...opened, canUndo: true, dirty: true });
  select('SampleDevice');
  fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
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
  fireEvent.click(screen.getByRole('button', { name: 'Open NodeSet…' }));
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
  },
};

async function createNew(uri = 'urn:example:boiler', view: EditorView = emptyView) {
  createMock.mockResolvedValueOnce(view);
  fireEvent.click(screen.getByRole('button', { name: 'New…' }));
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

function detailsHeading() {
  return screen.getByRole('heading', { level: 2 });
}

describe('App', () => {
  beforeEach(() => {
    vi.resetAllMocks();
    onCloseMock.mockResolvedValue(unlistenClose);
    menuActionMock.mockResolvedValue(unlistenMenu);
    menuLanguageMock.mockResolvedValue(undefined);
    restoreMock.mockResolvedValue({ loaded: [], failed: [] });
  });

  it('renders the title and an empty state', () => {
    renderInEnglish(<App />);
    expect(screen.getByRole('heading', { name: 'NodeWeaver' })).toBeInTheDocument();
    expect(screen.getByText('Open a NodeSet2.xml file to get started')).toBeInTheDocument();
    expect(screen.getByTestId('status-text')).toHaveTextContent('Ready');
    expect(screen.getByRole('button', { name: 'Undo' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Redo' })).toBeDisabled();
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
      fireEvent.click(screen.getByRole('button', { name: '新規作成…' }));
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
    fireEvent.click(screen.getByRole('button', { name: 'Open NodeSet…' }));

    await waitFor(() => expect(pickMock).toHaveBeenCalled());
    expect(openMock).not.toHaveBeenCalled();
    expect(screen.getByTestId('status-text')).toHaveTextContent('Ready');
  });

  it('shows the backend error message when opening fails', async () => {
    pickMock.mockResolvedValueOnce('/models/bad.xml');
    openMock.mockRejectedValueOnce('Root element must be UANodeSet, found Foo');
    renderInEnglish(<App />);
    fireEvent.click(screen.getByRole('button', { name: 'Open NodeSet…' }));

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
    fireEvent.click(screen.getByRole('button', { name: 'NodeSet を開く…' }));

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
    fireEvent.click(screen.getByRole('button', { name: 'Open NodeSet…' }));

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
          },
        ],
      },
    });

    const issues = screen.getByRole('region', {
      name: 'Validation issues (1)',
    });
    expect(issues).toHaveTextContent('NodeId ns=1;i=1001 is defined 2 times');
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
      expect(screen.getByRole('button', { name: 'Model info…' })).toBeDisabled();
      await openFile();
      applyMock.mockResolvedValueOnce({ ...sampleView, dirty: true, canUndo: true });
      fireEvent.click(screen.getByRole('button', { name: 'Model info…' }));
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

    it('keeps the dialog open and shows why the change failed', async () => {
      renderInJapanese(<App />);
      pickMock.mockResolvedValueOnce('/models/model.xml');
      openMock.mockResolvedValueOnce(sampleView);
      fireEvent.click(screen.getByRole('button', { name: 'NodeSet を開く…' }));
      await screen.findByRole('tree', { name: 'ノード' });
      applyMock.mockRejectedValueOnce({
        code: 'namespaceInUse',
        index: '1',
        uri: 'http://example.com/NodeWeaver/Sample',
        message: 'Namespace 1 is still in use and cannot be removed',
      });
      fireEvent.click(screen.getByRole('button', { name: 'モデル情報…' }));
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
      fireEvent.click(screen.getByRole('button', { name: 'Reference NodeSets…' }));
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
      fireEvent.click(screen.getByRole('button', { name: 'NodeSet を開く…' }));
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
      expect(screen.getByRole('button', { name: 'Reference NodeSets…' })).toBeDisabled();
      await openFile();
      fireEvent.click(screen.getByRole('button', { name: 'Reference NodeSets…' }));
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
      fireEvent.click(screen.getByRole('button', { name: 'Reference NodeSets…' }));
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
      fireEvent.click(screen.getByRole('button', { name: 'NodeSet を開く…' }));
      await screen.findByRole('tree', { name: 'ノード' });
      fireEvent.click(screen.getByRole('button', { name: '参照 NodeSet…' }));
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
    fireEvent.click(screen.getByRole('button', { name: 'Open NodeSet…' }));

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
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));

    await waitFor(() => expect(detailsHeading()).toHaveTextContent('Device'));
    expect(applyMock).toHaveBeenCalledWith({
      type: 'updateNode',
      nodeId: 'ns=1;i=1001',
      browseName: '1:SampleDevice',
      displayName: { text: 'Device' },
    });
    expect(screen.getByRole('treeitem', { name: 'Device' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Undo' })).toBeEnabled();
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
      expect(screen.queryByRole('tab')).toBeNull();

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

    it('copies and pastes nodes with the toolbar and the keyboard', async () => {
      renderInEnglish(<App />);
      await openFile();
      const copyButton = screen.getByRole('button', { name: 'Copy' });
      const pasteButton = screen.getByRole('button', { name: 'Paste' });
      expect(copyButton).toBeDisabled();
      expect(pasteButton).toBeDisabled();

      select('Temperature');
      copyMock.mockResolvedValueOnce(1);
      fireEvent.keyDown(window, { key: 'c', metaKey: true });
      await waitFor(() => expect(status()).toHaveTextContent('Copied 1 node'));
      expect(copyMock).toHaveBeenLastCalledWith(['ns=1;i=1002']);
      expect(pasteButton).toBeEnabled();
      expect(pasteButton).toHaveAttribute('title', 'Paste under Temperature (⌘V)');

      pasteMock.mockResolvedValueOnce(edited({ focusNodeId: 'ns=1;i=2000' }));
      fireEvent.keyDown(window, { key: 'v', metaKey: true });
      await waitFor(() => expect(status()).toHaveTextContent('Pasted 1 node'));
      expect(pasteMock).toHaveBeenLastCalledWith('ns=1;i=1002');
      // 貼り付けたノードを選ぶ
      expect(detailsHeading()).toHaveTextContent('Reset');

      // 何も選んでいなければ最上位に貼り付ける
      addToSelection('Reset');
      expect(copyButton).toBeDisabled();
      expect(pasteButton).toHaveAttribute('title', 'Paste at the top level (⌘V)');
      pasteMock.mockResolvedValueOnce(edited());
      fireEvent.click(pasteButton);
      await waitFor(() => expect(pasteMock).toHaveBeenLastCalledWith(null));

      // ツールバーのボタンでも複数のノードをコピーできる
      select('SampleDevice');
      addToSelection('Reset');
      copyMock.mockResolvedValueOnce(2);
      fireEvent.click(copyButton);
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
      fireEvent.click(screen.getByRole('button', { name: 'Copy' }));
      await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
      pasteMock.mockRejectedValueOnce({
        code: 'cannotPasteInto',
        nodeId: 'ns=1;i=2000',
        message: '',
      });
      fireEvent.click(screen.getByRole('button', { name: 'Paste' }));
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
      fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
      await screen.findByLabelText('Unsaved changes');
      pickSaveMock.mockResolvedValueOnce(null);
      fireEvent.click(screen.getByRole('button', { name: 'Save' }));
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

  describe('importing nodes', () => {
    const source = {
      name: 'Boilers.NodeSet2.xml',
      nodes: sampleOverview.nodes,
      tree: sampleOverview.tree,
    };

    async function openImportDialog() {
      renderInEnglish(<App />);
      expect(screen.getByRole('button', { name: 'Import nodes…' })).toBeDisabled();
      await openFile();
      fireEvent.click(screen.getByRole('button', { name: 'Import nodes…' }));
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
      fireEvent.click(screen.getByRole('button', { name: 'Import nodes…' }));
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
      expect(screen.getByRole('button', { name: 'Export…' })).toBeDisabled();
      await openFile();
      select('Temperature');
      fireEvent.click(screen.getByRole('button', { name: 'Export…' }));
      const dialog = screen.getByRole('dialog', { name: 'Export nodes' });
      fireEvent.click(within(dialog).getByRole('radio', { name: 'Markdown' }));

      pickExportMock.mockResolvedValueOnce('/out/temperature.md');
      exportMock.mockResolvedValueOnce(undefined);
      fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
      await waitFor(() =>
        expect(screen.queryByRole('dialog', { name: 'Export nodes' })).not.toBeInTheDocument(),
      );
      expect(pickExportMock).toHaveBeenCalledWith('markdown', '/models/model.md');
      expect(exportMock).toHaveBeenCalledWith(['ns=1;i=1002'], 'markdown', '/out/temperature.md');
      expect(screen.getByTestId('status-text')).toHaveTextContent('Exported to temperature.md');
    });

    it('exports every node of a new NodeSet and keeps the dialog open on failure', async () => {
      renderInEnglish(<App />);
      await createNew();

      fireEvent.click(screen.getByRole('button', { name: 'Export…' }));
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
      expect(exportMock).toHaveBeenCalledWith([], 'csv', '/out/nodes.csv');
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
      expect(screen.getByRole('button', { name: 'Add from CSV…' })).toBeDisabled();
      await openFile();

      // 選ぶのをやめたら何も開かない
      pickCsvMock.mockResolvedValueOnce(null);
      fireEvent.click(screen.getByRole('button', { name: 'Add from CSV…' }));
      await waitFor(() => expect(pickCsvMock).toHaveBeenCalledTimes(1));
      expect(screen.queryByRole('dialog')).toBeNull();

      pickCsvMock.mockResolvedValueOnce('/in/nodes.csv');
      previewCsvMock.mockResolvedValueOnce(rows);
      fireEvent.click(screen.getByRole('button', { name: 'Add from CSV…' }));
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
      fireEvent.click(screen.getByRole('button', { name: 'Add from CSV…' }));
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
      fireEvent.click(screen.getByRole('button', { name: 'Add from CSV…' }));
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
      expect(screen.getByRole('button', { name: 'Compare…' })).toBeDisabled();
      await openFile();

      // 選ぶのをやめたら何もしない
      pickMock.mockResolvedValueOnce(null);
      fireEvent.click(screen.getByRole('button', { name: 'Compare…' }));
      await waitFor(() => expect(pickMock).toHaveBeenCalledTimes(2));
      expect(compareMock).not.toHaveBeenCalled();

      pickMock.mockResolvedValueOnce('/models/old.xml');
      compareMock.mockResolvedValueOnce(comparison);
      fireEvent.click(screen.getByRole('button', { name: 'Compare…' }));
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
      fireEvent.click(screen.getByRole('button', { name: 'Compare…' }));
      expect(await screen.findByRole('alert')).toHaveTextContent('dialog failed');

      pickMock.mockResolvedValueOnce('/models/broken.xml');
      compareMock.mockRejectedValueOnce({
        code: 'malformedXml',
        detail: 'bad tag',
        message: 'Malformed XML: bad tag',
      });
      fireEvent.click(screen.getByRole('button', { name: 'Compare…' }));
      expect(await screen.findByRole('alert')).toHaveTextContent('bad tag');
      expect(screen.queryByRole('region', { name: /Differences from/ })).toBeNull();
    });

    it('drops the comparison when another NodeSet is opened', async () => {
      renderInEnglish(<App />);
      await openFile();
      pickMock.mockResolvedValueOnce('/models/old.xml');
      compareMock.mockResolvedValueOnce(comparison);
      fireEvent.click(screen.getByRole('button', { name: 'Compare…' }));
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
      expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
      expect(screen.getByRole('button', { name: 'Save As…' })).toBeEnabled();
    });

    it('closes the dialog without creating when cancelled', async () => {
      renderInEnglish(<App />);
      fireEvent.click(screen.getByRole('button', { name: 'New…' }));
      fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));

      expect(screen.queryByRole('dialog')).toBeNull();
      expect(createMock).not.toHaveBeenCalled();
      expect(screen.getByText(messages.en.emptyState)).toBeInTheDocument();
    });

    it('keeps the dialog open and shows why creation failed', async () => {
      renderInEnglish(<App />);
      createMock.mockRejectedValueOnce('The namespace URI is empty');
      fireEvent.click(screen.getByRole('button', { name: 'New…' }));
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
      fireEvent.click(screen.getByRole('button', { name: '新規作成…' }));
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
      fireEvent.click(screen.getByRole('button', { name: 'New…' }));
      await waitFor(() =>
        expect(confirmMock).toHaveBeenCalledWith(messages.en.discardDialog('model.xml')),
      );
      expect(screen.queryByRole('dialog')).toBeNull();

      confirmMock.mockResolvedValueOnce(true);
      fireEvent.click(screen.getByRole('button', { name: 'New…' }));
      expect(await screen.findByRole('dialog', { name: 'New NodeSet' })).toBeInTheDocument();
    });

    it('shows an error when the confirmation cannot be shown', async () => {
      renderInEnglish(<App />);
      await openAndEdit();

      confirmMock.mockRejectedValueOnce(new Error('dialog unavailable'));
      fireEvent.click(screen.getByRole('button', { name: 'New…' }));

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
      fireEvent.click(screen.getByRole('button', { name: 'Save' }));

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
    expect(await screen.findByRole('button', { name: 'Undo' })).toBeEnabled();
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
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('NodeId ns=1;i=1001 already exists');
    expect(detailsHeading()).toHaveTextContent('SampleDevice');
  });

  it('undoes and redoes with the toolbar buttons', async () => {
    renderInEnglish(<App />);
    await openFile('/models/model.xml', { ...sampleView, canUndo: true });
    const undoButton = screen.getByRole('button', { name: 'Undo' });
    const redoButton = screen.getByRole('button', { name: 'Redo' });
    expect(undoButton).toBeEnabled();
    expect(redoButton).toBeDisabled();

    undoMock.mockResolvedValueOnce(viewWithoutReset({ canRedo: true }));
    fireEvent.click(undoButton);
    await waitFor(() => expect(redoButton).toBeEnabled());
    expect(screen.queryByRole('treeitem', { name: 'Reset' })).toBeNull();
    expect(undoButton).toBeDisabled();

    redoMock.mockResolvedValueOnce({ ...sampleView, canUndo: true });
    fireEvent.click(redoButton);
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

  it('ignores shortcuts when there is nothing to undo or redo', async () => {
    renderInEnglish(<App />);
    fireEvent.keyDown(window, { key: 'z', metaKey: true });
    await openFile();
    fireEvent.keyDown(window, { key: 'z', metaKey: true });
    fireEvent.keyDown(window, { key: 'z', metaKey: true, shiftKey: true });
    expect(undoMock).not.toHaveBeenCalled();
    expect(redoMock).not.toHaveBeenCalled();
    expect(within(screen.getByRole('banner')).getByRole('button', { name: 'Undo' })).toBeDisabled();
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
    expect(screen.getByRole('button', { name: 'Apply' })).toBeInTheDocument();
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
      expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
      expect(screen.getByRole('button', { name: 'Save As…' })).toBeDisabled();

      await openFile();
      expect(screen.getByTestId('file-name')).toHaveTextContent('model.xml');
      expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
      expect(screen.getByRole('button', { name: 'Save As…' })).toBeEnabled();
      expect(screen.queryByLabelText('Unsaved changes')).toBeNull();

      await openAndEdit();
      expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled();
    });

    it('saves to the opened file and clears the unsaved indicator', async () => {
      renderInEnglish(<App />);
      await openAndEdit();

      saveMock.mockResolvedValueOnce({ ...sampleView, canUndo: true });
      fireEvent.click(screen.getByRole('button', { name: 'Save' }));

      await waitFor(() =>
        expect(screen.getByTestId('status-text')).toHaveTextContent('Saved model.xml'),
      );
      expect(saveMock).toHaveBeenCalledTimes(1);
      expect(confirmMock).not.toHaveBeenCalled();
      expect(screen.queryByLabelText('Unsaved changes')).toBeNull();
      expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
      expect(screen.getByRole('button', { name: 'Undo' })).toBeEnabled();
    });

    it('keeps unapplied form input when saving', async () => {
      renderInEnglish(<App />);
      await openAndEdit();
      fireEvent.change(screen.getByLabelText('Description'), {
        target: { value: 'draft' },
      });

      saveMock.mockResolvedValueOnce(sampleView);
      fireEvent.click(screen.getByRole('button', { name: 'Save' }));

      await waitFor(() => expect(screen.getByTestId('status-text')).toHaveTextContent('Saved'));
      expect(screen.getByLabelText('Description')).toHaveValue('draft');
    });

    it('saves to a new file with Save As…', async () => {
      renderInEnglish(<App />);
      await openFile();

      pickSaveMock.mockResolvedValueOnce('/models/copy.xml');
      saveAsMock.mockResolvedValueOnce(sampleView);
      fireEvent.click(screen.getByRole('button', { name: 'Save As…' }));

      await waitFor(() =>
        expect(screen.getByTestId('status-text')).toHaveTextContent('Saved copy.xml'),
      );
      expect(pickSaveMock).toHaveBeenCalledWith('/models/model.xml');
      expect(saveAsMock).toHaveBeenCalledWith('/models/copy.xml');
      expect(screen.getByTestId('file-name')).toHaveTextContent('copy.xml');

      await openAndEditAgain();
      fireEvent.click(screen.getByRole('button', { name: 'Save As…' }));
      await waitFor(() => expect(pickSaveMock).toHaveBeenLastCalledWith('/models/copy.xml'));
    });

    it('does nothing when Save As… is cancelled', async () => {
      renderInEnglish(<App />);
      await openFile();

      pickSaveMock.mockResolvedValueOnce(null);
      fireEvent.click(screen.getByRole('button', { name: 'Save As…' }));

      await waitFor(() => expect(pickSaveMock).toHaveBeenCalled());
      expect(saveAsMock).not.toHaveBeenCalled();
      expect(screen.getByTestId('file-name')).toHaveTextContent('model.xml');
    });

    it('asks before saving a file whose unsupported content would be lost', async () => {
      renderInEnglish(<App />);
      await openAndEdit({ ...sampleView, droppedContent: ['Extensions'] });

      confirmMock.mockResolvedValueOnce(false);
      fireEvent.click(screen.getByRole('button', { name: 'Save' }));
      await waitFor(() =>
        expect(confirmMock).toHaveBeenCalledWith(messages.en.dataLossDialog(['Extensions'])),
      );
      expect(saveMock).not.toHaveBeenCalled();
      expect(screen.getByLabelText('Unsaved changes')).toBeInTheDocument();

      confirmMock.mockResolvedValueOnce(true);
      saveMock.mockResolvedValueOnce(sampleView);
      fireEvent.click(screen.getByRole('button', { name: 'Save' }));
      await waitFor(() => expect(saveMock).toHaveBeenCalledTimes(1));
    });

    it('shows save errors and keeps the unsaved indicator', async () => {
      renderInEnglish(<App />);
      await openAndEdit();

      saveMock.mockRejectedValueOnce('Failed to write /models/model.xml: Permission denied');
      fireEvent.click(screen.getByRole('button', { name: 'Save' }));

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
      fireEvent.click(screen.getByRole('button', { name: 'Open NodeSet…' }));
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
      expect(screen.getByRole('button', { name: 'NodeSet を開く…' })).toBeInTheDocument();
      expect(screen.getByRole('button', { name: '保存' })).toBeDisabled();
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

      expect(screen.getByRole('button', { name: 'Open NodeSet…' })).toBeInTheDocument();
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
            },
          ],
        },
      });
      fireEvent.click(screen.getByRole('button', { name: 'NodeSet を開く…' }));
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
