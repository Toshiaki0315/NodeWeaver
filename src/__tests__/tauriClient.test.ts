import { describe, it, expect, vi, beforeEach } from 'vitest';

const invokeMock = vi.fn();
const openDialogMock = vi.fn();
const askMock = vi.fn();
const saveDialogMock = vi.fn();
const onCloseRequestedMock = vi.fn();
const listenMock = vi.fn();
const onFocusChangedMock = vi.fn();
const windowLabelMock = vi.fn(() => 'main');

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: (...args: unknown[]) => listenMock(...args),
}));

vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({
    label: windowLabelMock(),
    onCloseRequested: (...args: unknown[]) => onCloseRequestedMock(...args),
    onFocusChanged: (...args: unknown[]) => onFocusChangedMock(...args),
  }),
}));

vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: (...args: unknown[]) => openDialogMock(...args),
  ask: (...args: unknown[]) => askMock(...args),
  save: (...args: unknown[]) => saveDialogMock(...args),
}));

import {
  addCsvNodes,
  assignNodeIds,
  exportNodeIdCsv,
  previewNodeIdAssignment,
  compareNodeSet,
  applyEdit,
  confirm,
  createNodeSet,
  exportNodesTable,
  getAppVersion,
  getReferenceGraph,
  getInheritedMembers,
  getAvailableMembers,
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
  copyNodes,
  pasteNodes,
  onMenuAction,
  openSampleNodeSet,
  openModelDesign,
  pickModelDesignFile,
  loadReferenceNodeSet,
  onCloseRequested,
  getNetworkGraph,
  pickImagePath,
  saveImage,
  isNetworkWindow,
  onWindowFocus,
  openNetworkWindow,
  openImportSource,
  openNodeSet,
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
} from '../services/tauriClient';
import { sampleGraph, sampleView } from './fixtures';

describe('tauriClient', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    openDialogMock.mockReset();
    askMock.mockReset();
    saveDialogMock.mockReset();
    onCloseRequestedMock.mockReset();
  });

  it('onCloseRequested lets the handler cancel closing the window', async () => {
    const unlisten = vi.fn();
    onCloseRequestedMock.mockResolvedValue(unlisten);
    const handler = vi.fn<() => Promise<boolean>>();

    await expect(onCloseRequested(handler)).resolves.toBe(unlisten);
    const listener = onCloseRequestedMock.mock.calls[0][0] as (event: {
      preventDefault: () => void;
    }) => Promise<void>;

    const allowed = { preventDefault: vi.fn() };
    handler.mockResolvedValueOnce(true);
    await listener(allowed);
    expect(allowed.preventDefault).not.toHaveBeenCalled();

    const cancelled = { preventDefault: vi.fn() };
    handler.mockResolvedValueOnce(false);
    await listener(cancelled);
    expect(cancelled.preventDefault).toHaveBeenCalledTimes(1);
  });

  it('saveNodeSet and saveNodeSetAs invoke the save commands', async () => {
    invokeMock.mockResolvedValue(sampleView);

    await expect(saveNodeSet()).resolves.toBe(sampleView);
    expect(invokeMock).toHaveBeenLastCalledWith('save_nodeset');
    await expect(saveNodeSetAs('/tmp/copy.xml')).resolves.toBe(sampleView);
    expect(invokeMock).toHaveBeenLastCalledWith('save_nodeset_as', {
      path: '/tmp/copy.xml',
    });
  });

  it('pickSavePath opens an XML save dialog starting at the given path', async () => {
    saveDialogMock.mockResolvedValue('/tmp/copy.xml');

    await expect(pickSavePath('/tmp/model.xml')).resolves.toBe('/tmp/copy.xml');
    expect(saveDialogMock).toHaveBeenCalledWith({
      defaultPath: '/tmp/model.xml',
      filters: [{ name: 'NodeSet2 XML', extensions: ['xml'] }],
    });
    saveDialogMock.mockResolvedValueOnce(null);
    await pickExportPath('xmlSchema', '/out/model.xsd');
    expect(saveDialogMock).toHaveBeenLastCalledWith({
      defaultPath: '/out/model.xsd',
      filters: [{ name: 'XML Schema', extensions: ['xsd'] }],
    });
    saveDialogMock.mockResolvedValueOnce(null);
    await pickExportPath('jsonSchema', '/out/model.schema.json');
    expect(saveDialogMock).toHaveBeenLastCalledWith({
      defaultPath: '/out/model.schema.json',
      filters: [{ name: 'JSON Schema', extensions: ['json'] }],
    });
    saveDialogMock.mockResolvedValueOnce(null);
    await pickExportPath('modelDesign', '/out/model.ModelDesign.xml');
    expect(saveDialogMock).toHaveBeenLastCalledWith({
      defaultPath: '/out/model.ModelDesign.xml',
      filters: [{ name: 'ModelDesign XML', extensions: ['xml'] }],
    });
    saveDialogMock.mockResolvedValueOnce(null);
    await pickExportPath('binarySchema', '/out/model.Types.bsd');
    expect(saveDialogMock).toHaveBeenLastCalledWith({
      defaultPath: '/out/model.Types.bsd',
      filters: [{ name: 'OPC Binary Schema', extensions: ['bsd'] }],
    });
  });

  it('confirm shows a warning dialog with the given text', async () => {
    askMock.mockResolvedValue(true);
    const dialog = {
      title: 'ノードの削除',
      message: '「Temperature」を削除しますか？',
      okLabel: '削除',
      cancelLabel: 'キャンセル',
    };

    await expect(confirm(dialog)).resolves.toBe(true);
    expect(askMock).toHaveBeenCalledWith('「Temperature」を削除しますか？', {
      title: 'ノードの削除',
      kind: 'warning',
      okLabel: '削除',
      cancelLabel: 'キャンセル',
    });
  });

  it('setMenuLanguage invokes set_menu_language', async () => {
    invokeMock.mockResolvedValue(undefined);

    await setMenuLanguage('en');
    expect(invokeMock).toHaveBeenCalledWith('set_menu_language', { language: 'en' });
  });

  it('getAppVersion invokes the get_app_version command', async () => {
    invokeMock.mockResolvedValue('0.1.0');

    await expect(getAppVersion()).resolves.toBe('0.1.0');
    expect(invokeMock).toHaveBeenCalledWith('get_app_version');
  });

  it('openNodeSet invokes open_nodeset with the file path', async () => {
    invokeMock.mockResolvedValue(sampleView);

    await expect(openNodeSet('/tmp/model.xml')).resolves.toBe(sampleView);
    expect(invokeMock).toHaveBeenCalledWith('open_nodeset', {
      path: '/tmp/model.xml',
    });
  });

  it('createNodeSet invokes create_nodeset with the namespace URI', async () => {
    invokeMock.mockResolvedValue(sampleView);

    await expect(createNodeSet('urn:example:boiler')).resolves.toBe(sampleView);
    expect(invokeMock).toHaveBeenCalledWith('create_nodeset', {
      namespaceUri: 'urn:example:boiler',
    });
  });

  it('pickNodeSetFile opens a single-file XML dialog and returns the path', async () => {
    openDialogMock.mockResolvedValue('/tmp/model.xml');

    await expect(pickNodeSetFile()).resolves.toBe('/tmp/model.xml');
    expect(openDialogMock).toHaveBeenCalledWith({
      multiple: false,
      directory: false,
      filters: [{ name: 'NodeSet2 XML', extensions: ['xml'] }],
    });
  });

  it('pickNodeSetFile returns null when the dialog is cancelled', async () => {
    openDialogMock.mockResolvedValue(null);

    await expect(pickNodeSetFile()).resolves.toBeNull();
  });

  it('applyEdit invokes apply_edit with the edit command', async () => {
    invokeMock.mockResolvedValue(sampleView);
    const edit = { type: 'deleteNode', nodeId: 'ns=1;i=1001' } as const;

    await expect(applyEdit(edit)).resolves.toBe(sampleView);
    expect(invokeMock).toHaveBeenCalledWith('apply_edit', { edit });
  });

  it('undo and redo invoke their commands', async () => {
    invokeMock.mockResolvedValue(sampleView);

    await expect(undo()).resolves.toBe(sampleView);
    expect(invokeMock).toHaveBeenLastCalledWith('undo');
    await expect(redo()).resolves.toBe(sampleView);
    expect(invokeMock).toHaveBeenLastCalledWith('redo');
  });

  it('loadReferenceNodeSet and removeReferenceNodeSet invoke their commands', async () => {
    invokeMock.mockResolvedValue(sampleView);

    await expect(loadReferenceNodeSet('/ua/Opc.Ua.Di.NodeSet2.xml')).resolves.toBe(sampleView);
    expect(invokeMock).toHaveBeenLastCalledWith('load_reference_nodeset', {
      path: '/ua/Opc.Ua.Di.NodeSet2.xml',
    });
    await expect(removeReferenceNodeSet('http://opcfoundation.org/UA/DI/')).resolves.toBe(
      sampleView,
    );
    expect(invokeMock).toHaveBeenLastCalledWith('remove_reference_nodeset', {
      namespaceUri: 'http://opcfoundation.org/UA/DI/',
    });
  });

  it('openImportSource and importNodes invoke their commands', async () => {
    const source = { name: 'Boilers.xml', nodes: [], tree: [] };
    invokeMock.mockResolvedValueOnce(source);
    await expect(openImportSource('/models/Boilers.xml')).resolves.toBe(source);
    expect(invokeMock).toHaveBeenLastCalledWith('open_import_source', {
      path: '/models/Boilers.xml',
    });
    invokeMock.mockResolvedValueOnce(sampleView);
    const parent = { nodeId: 'ns=1;i=5', referenceType: 'Organizes' };
    await expect(importNodes(['ns=1;i=1'], parent)).resolves.toBe(sampleView);
    expect(invokeMock).toHaveBeenLastCalledWith('import_nodes', {
      nodeIds: ['ns=1;i=1'],
      parent,
    });
  });

  it('openModelDesign invokes its command with the path', async () => {
    const opened = { name: 'Boiler.NodeSet2.xml', view: sampleView, unresolved: [] };
    invokeMock.mockResolvedValueOnce(opened);
    await expect(openModelDesign('/a/Boiler.ModelDesign.xml')).resolves.toBe(opened);
    expect(invokeMock).toHaveBeenLastCalledWith('open_model_design', {
      path: '/a/Boiler.ModelDesign.xml',
    });
  });

  it('pickModelDesignFile opens an XML file dialog', async () => {
    openDialogMock.mockResolvedValueOnce('/a/Boiler.ModelDesign.xml');
    await expect(pickModelDesignFile()).resolves.toBe('/a/Boiler.ModelDesign.xml');
    expect(openDialogMock).toHaveBeenLastCalledWith({
      multiple: false,
      directory: false,
      filters: [{ name: 'ModelDesign XML', extensions: ['xml'] }],
    });
  });

  it('openSampleNodeSet invokes its command', async () => {
    const sample = { name: 'BoilerPlant.NodeSet2.xml', view: sampleView };
    invokeMock.mockResolvedValueOnce(sample);
    await expect(openSampleNodeSet()).resolves.toBe(sample);
    expect(invokeMock).toHaveBeenLastCalledWith('open_sample_nodeset');
  });

  it('reads the network graph and opens the network window', async () => {
    const graph = { nodes: [], edges: [], roots: [], namespaces: [], unresolved: 0 };
    invokeMock.mockResolvedValueOnce(graph);
    await expect(getNetworkGraph()).resolves.toBe(graph);
    expect(invokeMock).toHaveBeenLastCalledWith('get_network_graph');
    invokeMock.mockResolvedValueOnce(undefined);
    await openNetworkWindow('model.xml — Network view');
    expect(invokeMock).toHaveBeenLastCalledWith('open_network_window', {
      title: 'model.xml — Network view',
    });
  });

  it('asks where to save a PNG and saves its bytes', async () => {
    saveDialogMock.mockResolvedValueOnce('/out/network.png');
    await expect(pickImagePath('network.png')).resolves.toBe('/out/network.png');
    expect(saveDialogMock).toHaveBeenLastCalledWith({
      defaultPath: 'network.png',
      filters: [{ name: 'PNG', extensions: ['png'] }],
    });
    invokeMock.mockResolvedValueOnce(undefined);
    await saveImage('/out/network.png', new Uint8Array([137, 80, 78, 71]));
    expect(invokeMock).toHaveBeenLastCalledWith('save_image', {
      path: '/out/network.png',
      data: [137, 80, 78, 71],
    });
  });

  it('tells the network window from the main window', () => {
    expect(isNetworkWindow()).toBe(false);
    windowLabelMock.mockReturnValueOnce('network');
    expect(isNetworkWindow()).toBe(true);
    // Tauri の外（ブラウザでの表示）ではウインドウを調べられない
    windowLabelMock.mockImplementationOnce(() => {
      throw new Error('no Tauri');
    });
    expect(isNetworkWindow()).toBe(false);
  });

  it('onWindowFocus calls the handler when the window gets focus', async () => {
    const unlisten = vi.fn();
    onFocusChangedMock.mockResolvedValueOnce(unlisten);
    const handler = vi.fn();
    await expect(onWindowFocus(handler)).resolves.toBe(unlisten);
    const listener = onFocusChangedMock.mock.calls[0][0] as (event: { payload: boolean }) => void;
    listener({ payload: false });
    expect(handler).not.toHaveBeenCalled();
    listener({ payload: true });
    expect(handler).toHaveBeenCalledTimes(1);
  });

  it('onMenuAction passes the menu items the frontend handles', async () => {
    const unlisten = vi.fn();
    listenMock.mockResolvedValueOnce(unlisten);
    const handler = vi.fn();
    await expect(onMenuAction(handler)).resolves.toBe(unlisten);
    expect(listenMock.mock.calls[0][0]).toBe('menu-action');
    const listener = listenMock.mock.calls[0][1] as (event: { payload: string }) => void;
    listener({ payload: 'help' });
    listener({ payload: 'openSample' });
    listener({ payload: 'save' });
    listener({ payload: 'copyNodes' });
    listener({ payload: 'networkView' });
    listener({ payload: 'somethingElse' });
    expect(handler.mock.calls).toEqual([
      ['help'],
      ['openSample'],
      ['save'],
      ['copyNodes'],
      ['networkView'],
    ]);
  });

  it('reads and clears the recent files', async () => {
    invokeMock.mockResolvedValueOnce(['/models/a.xml']);
    await expect(getRecentFiles()).resolves.toEqual(['/models/a.xml']);
    expect(invokeMock).toHaveBeenLastCalledWith('get_recent_files');
    invokeMock.mockResolvedValueOnce(undefined);
    await clearRecentFiles();
    expect(invokeMock).toHaveBeenLastCalledWith('clear_recent_files');
  });

  it('onOpenRecent passes the file chosen in Open Recent', async () => {
    const unlisten = vi.fn();
    listenMock.mockResolvedValueOnce(unlisten);
    const handler = vi.fn();
    await expect(onOpenRecent(handler)).resolves.toBe(unlisten);
    const [event, listener] = listenMock.mock.lastCall as [
      string,
      (event: { payload: string }) => void,
    ];
    expect(event).toBe('menu-open-recent');
    listener({ payload: '/models/a.xml' });
    expect(handler).toHaveBeenCalledWith('/models/a.xml');
  });

  it('setMenuState tells the menu bar which items can be used', async () => {
    invokeMock.mockResolvedValueOnce(undefined);
    await setMenuState({ save: false, undo: true });
    expect(invokeMock).toHaveBeenLastCalledWith('set_menu_state', {
      enabled: { save: false, undo: true },
    });
  });

  it('copyNodes and pasteNodes invoke their commands', async () => {
    invokeMock.mockResolvedValueOnce(2);
    await expect(copyNodes(['ns=1;i=1', 'ns=1;i=2'])).resolves.toBe(2);
    expect(invokeMock).toHaveBeenLastCalledWith('copy_nodes', {
      nodeIds: ['ns=1;i=1', 'ns=1;i=2'],
    });
    invokeMock.mockResolvedValueOnce(sampleView);
    await expect(pasteNodes('ns=1;i=5')).resolves.toBe(sampleView);
    expect(invokeMock).toHaveBeenLastCalledWith('paste_nodes', { parent: 'ns=1;i=5' });
    invokeMock.mockResolvedValueOnce(sampleView);
    await pasteNodes(null);
    expect(invokeMock).toHaveBeenLastCalledWith('paste_nodes', { parent: null });
  });

  it('previewCsvNodes and addCsvNodes invoke their commands', async () => {
    invokeMock.mockResolvedValueOnce([]);
    await expect(previewCsvNodes('/in/nodes.csv')).resolves.toEqual([]);
    expect(invokeMock).toHaveBeenLastCalledWith('preview_csv_nodes', { path: '/in/nodes.csv' });
    invokeMock.mockResolvedValueOnce(sampleView);
    await expect(addCsvNodes('/in/nodes.csv')).resolves.toBe(sampleView);
    expect(invokeMock).toHaveBeenLastCalledWith('add_csv_nodes', { path: '/in/nodes.csv' });
  });

  it('exports, previews and assigns ModelCompiler NodeIds', async () => {
    invokeMock.mockResolvedValueOnce(undefined);
    await exportNodeIdCsv('/out/Model.NodeIds.csv');
    expect(invokeMock).toHaveBeenLastCalledWith('export_node_id_csv_file', {
      path: '/out/Model.NodeIds.csv',
    });
    const plan = { assigned: [], unmatched: [], ambiguous: [], conflicts: [], invalidLines: [] };
    invokeMock.mockResolvedValueOnce(plan);
    await expect(previewNodeIdAssignment('/in/ids.csv')).resolves.toBe(plan);
    expect(invokeMock).toHaveBeenLastCalledWith('preview_node_id_assignment', {
      path: '/in/ids.csv',
    });
    invokeMock.mockResolvedValueOnce(sampleView);
    await expect(assignNodeIds('/in/ids.csv')).resolves.toBe(sampleView);
    expect(invokeMock).toHaveBeenLastCalledWith('assign_node_ids', { path: '/in/ids.csv' });
  });

  it('compareNodeSet invokes compare_nodeset with the path', async () => {
    const comparison = { name: 'old.xml', nodes: [] };
    invokeMock.mockResolvedValueOnce(comparison);
    await expect(compareNodeSet('/in/old.xml')).resolves.toBe(comparison);
    expect(invokeMock).toHaveBeenLastCalledWith('compare_nodeset', { path: '/in/old.xml' });
  });

  it('pickCsvFile opens a single-file CSV dialog', async () => {
    openDialogMock.mockResolvedValueOnce('/in/nodes.csv');
    await expect(pickCsvFile()).resolves.toBe('/in/nodes.csv');
    expect(openDialogMock).toHaveBeenLastCalledWith({
      multiple: false,
      directory: false,
      filters: [{ name: 'CSV', extensions: ['csv'] }],
    });
  });

  it('exportNodesTable invokes export_nodes_table', async () => {
    invokeMock.mockResolvedValueOnce(undefined);
    await exportNodesTable(['ns=1;i=1'], 'markdown', ['Draft'], '/out/nodes.md');
    expect(invokeMock).toHaveBeenLastCalledWith('export_nodes_table', {
      nodeIds: ['ns=1;i=1'],
      format: 'markdown',
      excluded: ['Draft'],
      path: '/out/nodes.md',
    });
  });

  it('pickExportPath opens a save dialog for the chosen format', async () => {
    saveDialogMock.mockResolvedValueOnce('/out/nodes.csv');
    await expect(pickExportPath('csv', '/out/model.csv')).resolves.toBe('/out/nodes.csv');
    expect(saveDialogMock).toHaveBeenLastCalledWith({
      defaultPath: '/out/model.csv',
      filters: [{ name: 'CSV', extensions: ['csv'] }],
    });
    saveDialogMock.mockResolvedValueOnce(null);
    await expect(pickExportPath('markdown')).resolves.toBeNull();
    expect(saveDialogMock).toHaveBeenLastCalledWith({
      defaultPath: undefined,
      filters: [{ name: 'Markdown', extensions: ['md'] }],
    });
    saveDialogMock.mockResolvedValueOnce(null);
    await expect(pickExportPath('nodeSet', '/out/model.subset.xml')).resolves.toBeNull();
    expect(saveDialogMock).toHaveBeenLastCalledWith({
      defaultPath: '/out/model.subset.xml',
      filters: [{ name: 'NodeSet2 XML', extensions: ['xml'] }],
    });
  });

  it('restoreReferenceNodeSets invokes restore_reference_nodesets', async () => {
    const report = { loaded: ['Opc.Ua.Di.NodeSet2.xml'], failed: [] };
    invokeMock.mockResolvedValue(report);
    await expect(restoreReferenceNodeSets()).resolves.toBe(report);
    expect(invokeMock).toHaveBeenLastCalledWith('restore_reference_nodesets');
  });

  it('getInheritedMembers and getTypeHierarchy invoke their commands', async () => {
    invokeMock.mockResolvedValue([]);
    await expect(getInheritedMembers('ns=1;i=1001')).resolves.toEqual([]);
    expect(invokeMock).toHaveBeenCalledWith('get_inherited_members', { nodeId: 'ns=1;i=1001' });
    await expect(getAvailableMembers('ns=1;i=5002')).resolves.toEqual([]);
    expect(invokeMock).toHaveBeenCalledWith('get_available_members', { nodeId: 'ns=1;i=5002' });
    await expect(getTypeHierarchy(true)).resolves.toEqual([]);
    expect(invokeMock).toHaveBeenCalledWith('get_type_hierarchy', { includeReferences: true });
    await expect(getTypeDetails('i=2041')).resolves.toEqual([]);
    expect(invokeMock).toHaveBeenCalledWith('get_type_details', { nodeId: 'i=2041' });
    await expect(getUnits()).resolves.toEqual([]);
    expect(invokeMock).toHaveBeenCalledWith('get_units');
  });

  it('uses the UA Cloud Library', async () => {
    invokeMock.mockResolvedValueOnce(true);
    await expect(hasCloudApiKey()).resolves.toBe(true);
    expect(invokeMock).toHaveBeenLastCalledWith('has_cloud_api_key');
    invokeMock.mockResolvedValueOnce(undefined);
    await setCloudApiKey('CL-1');
    expect(invokeMock).toHaveBeenLastCalledWith('set_cloud_api_key', { key: 'CL-1' });
    invokeMock.mockResolvedValueOnce([]);
    await expect(searchCloudLibrary('DI', 50)).resolves.toEqual([]);
    expect(invokeMock).toHaveBeenLastCalledWith('search_cloud_library', { query: 'DI', offset: 50 });
    invokeMock.mockResolvedValueOnce('/data/DI.7.NodeSet2.xml');
    await expect(downloadCloudNodeSet(7)).resolves.toBe('/data/DI.7.NodeSet2.xml');
    expect(invokeMock).toHaveBeenLastCalledWith('download_cloud_nodeset', { identifier: 7 });
  });

  it('reads and changes the validation options', async () => {
    const options = { rules: [{ rule: 'duplicateNodeId', enabled: false, severity: 'error' }] };
    invokeMock.mockResolvedValueOnce(options);
    await expect(getValidationOptions()).resolves.toBe(options);
    expect(invokeMock).toHaveBeenLastCalledWith('get_validation_options');
    invokeMock.mockResolvedValueOnce(null);
    await expect(setValidationOptions(options as never)).resolves.toBeNull();
    expect(invokeMock).toHaveBeenLastCalledWith('set_validation_options', { options });
  });

  it('getReferenceGraph invokes get_reference_graph with the node id', async () => {
    invokeMock.mockResolvedValue(sampleGraph);

    await expect(getReferenceGraph('ns=1;i=1001')).resolves.toBe(sampleGraph);
    expect(invokeMock).toHaveBeenCalledWith('get_reference_graph', {
      nodeId: 'ns=1;i=1001',
    });
  });
});
