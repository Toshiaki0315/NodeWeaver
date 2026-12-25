// キー入力と、それに割り当てたメニューの操作

import type { MenuAction } from './services/tauriClient';

/** テキスト入力欄（フォーム要素・編集可能領域）の中か */
export function isTextInput(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    target.closest('input, textarea, select, [contenteditable="true"]') !== null
  );
}

/**
 * かな漢字変換の途中のキー入力か（変換を確定する Enter や取り消す Escape など）。
 * WKWebView は変換を終えるキーを `isComposing` なしの keyCode 229 で送るので、両方を見る
 */
export function isImeKey(event: KeyboardEvent): boolean {
  return event.isComposing || event.keyCode === 229;
}

/** キー入力に割り当てた操作（メニューの操作の一部） */
export type ShortcutAction = Extract<
  MenuAction,
  'save' | 'saveAs' | 'undo' | 'redo' | 'copyNodes' | 'pasteNodes' | 'duplicate' | 'remove' | 'search'
>;

/**
 * キー入力に割り当てた操作（割り当てが無ければ null）。
 * テキスト入力欄の中の取り消し・コピー・貼り付け・削除と、画面の文字を選んでいるときのコピーは
 * ブラウザ標準に任せる
 */
export function shortcutAction(event: KeyboardEvent): ShortcutAction | null {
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
