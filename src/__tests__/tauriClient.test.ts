import { describe, it, expect, vi, beforeEach } from 'vitest';

const invokeMock = vi.fn();
const openDialogMock = vi.fn();
const askMock = vi.fn();
const saveDialogMock = vi.fn();
const onCloseRequestedMock = vi.fn();

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({
    onCloseRequested: (...args: unknown[]) => onCloseRequestedMock(...args),
  }),
}));

vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: (...args: unknown[]) => openDialogMock(...args),
  ask: (...args: unknown[]) => askMock(...args),
  save: (...args: unknown[]) => saveDialogMock(...args),
}));

import {
  applyEdit,
  confirmDataLoss,
  confirmDeletion,
  confirmCloseWithUnsavedChanges,
  confirmDiscardChanges,
  getAppVersion,
  getReferenceGraph,
  onCloseRequested,
  openNodeSet,
  pickNodeSetFile,
  pickSavePath,
  redo,
  saveNodeSet,
  saveNodeSetAs,
  undo,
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

  it('confirmCloseWithUnsavedChanges warns before quitting', async () => {
    askMock.mockResolvedValue(false);

    await expect(confirmCloseWithUnsavedChanges('model.xml')).resolves.toBe(false);
    expect(askMock).toHaveBeenCalledWith(
      'model.xml has unsaved changes. Quit NodeWeaver and discard them?',
      { title: 'Unsaved changes', kind: 'warning', okLabel: 'Quit', cancelLabel: 'Cancel' },
    );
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
  });

  it('confirmDiscardChanges warns about unsaved changes', async () => {
    askMock.mockResolvedValue(true);

    await expect(confirmDiscardChanges('model.xml')).resolves.toBe(true);
    expect(askMock).toHaveBeenCalledWith(
      'model.xml has unsaved changes. Discard them and open another file?',
      { title: 'Unsaved changes', kind: 'warning', okLabel: 'Discard', cancelLabel: 'Cancel' },
    );
  });

  it('confirmDataLoss lists the content that will not be saved', async () => {
    askMock.mockResolvedValue(false);

    await expect(confirmDataLoss(['Extensions', 'UAObject@Symbolic'])).resolves.toBe(false);
    expect(askMock).toHaveBeenCalledWith(
      'This file contains content NodeWeaver cannot keep. Saving will remove:\n\n' +
        '• Extensions\n• UAObject@Symbolic\n\nSave anyway?',
      { title: 'Content will be lost', kind: 'warning', okLabel: 'Save', cancelLabel: 'Cancel' },
    );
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

  it('confirmDeletion asks the user with a warning dialog', async () => {
    askMock.mockResolvedValue(true);

    await expect(confirmDeletion('Temperature')).resolves.toBe(true);
    expect(askMock).toHaveBeenCalledWith(
      'Delete "Temperature"? References to this node will also be removed.',
      { title: 'Delete node', kind: 'warning', okLabel: 'Delete', cancelLabel: 'Cancel' },
    );
  });

  it('getReferenceGraph invokes get_reference_graph with the node id', async () => {
    invokeMock.mockResolvedValue(sampleGraph);

    await expect(getReferenceGraph('ns=1;i=1001')).resolves.toBe(sampleGraph);
    expect(invokeMock).toHaveBeenCalledWith('get_reference_graph', {
      nodeId: 'ns=1;i=1001',
    });
  });
});
