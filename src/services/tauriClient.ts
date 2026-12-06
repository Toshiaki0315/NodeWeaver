import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ask, open, save } from '@tauri-apps/plugin-dialog';
import type { Edit, EditorView, ReferenceGraph } from '../types/nodeset';

export async function getAppVersion(): Promise<string> {
  return invoke<string>('get_app_version');
}

/** NodeSet2.xml を開いて編集対象にし、エディタの状態を取得する */
export async function openNodeSet(path: string): Promise<EditorView> {
  return invoke<EditorView>('open_nodeset', { path });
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

/** 指定ノードを中心とした参照関係グラフを取得する */
export async function getReferenceGraph(nodeId: string): Promise<ReferenceGraph> {
  return invoke<ReferenceGraph>('get_reference_graph', { nodeId });
}

/** ファイル選択ダイアログを開き、選択された NodeSet2.xml のパスを返す（キャンセル時は null） */
const NODESET_FILTERS = [{ name: 'NodeSet2 XML', extensions: ['xml'] }];

export async function pickNodeSetFile(): Promise<string | null> {
  return open({ multiple: false, directory: false, filters: NODESET_FILTERS });
}

/** 保存先選択ダイアログを開き、選ばれたパスを返す（キャンセル時は null） */
export async function pickSavePath(defaultPath?: string): Promise<string | null> {
  return save({ defaultPath, filters: NODESET_FILTERS });
}

/** 未保存の変更を破棄して別のファイルを開くかの確認ダイアログ */
export async function confirmDiscardChanges(fileName: string): Promise<boolean> {
  return ask(`${fileName} has unsaved changes. Discard them and open another file?`, {
    title: 'Unsaved changes',
    kind: 'warning',
    okLabel: 'Discard',
    cancelLabel: 'Cancel',
  });
}

/** 未保存の変更を破棄してアプリを終了するかの確認ダイアログ */
export async function confirmCloseWithUnsavedChanges(fileName: string): Promise<boolean> {
  return ask(`${fileName} has unsaved changes. Quit NodeWeaver and discard them?`, {
    title: 'Unsaved changes',
    kind: 'warning',
    okLabel: 'Quit',
    cancelLabel: 'Cancel',
  });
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

/** 読み込み時に取り込めなかった内容が保存で失われることの確認ダイアログ */
export async function confirmDataLoss(droppedContent: string[]): Promise<boolean> {
  const items = droppedContent.map((item) => `• ${item}`).join('\n');
  return ask(
    `This file contains content NodeWeaver cannot keep. Saving will remove:\n\n${items}\n\nSave anyway?`,
    { title: 'Content will be lost', kind: 'warning', okLabel: 'Save', cancelLabel: 'Cancel' },
  );
}

/** ノード削除の確認ダイアログ */
export async function confirmDeletion(label: string): Promise<boolean> {
  return ask(`Delete "${label}"? References to this node will also be removed.`, {
    title: 'Delete node',
    kind: 'warning',
    okLabel: 'Delete',
    cancelLabel: 'Cancel',
  });
}
