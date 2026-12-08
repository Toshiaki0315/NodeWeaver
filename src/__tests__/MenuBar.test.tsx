import { fireEvent, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { MenuBar } from '../components/MenuBar';
import { MENU_ACTIONS, type MenuAction } from '../services/tauriClient';
import { renderInEnglish, renderInJapanese } from './i18n';

const allEnabled = Object.fromEntries(MENU_ACTIONS.map((action) => [action, true])) as Record<
  MenuAction,
  boolean
>;

function renderMenuBar(enabled: Partial<Record<MenuAction, boolean>> = {}) {
  const onAction = vi.fn();
  renderInEnglish(<MenuBar enabled={{ ...allEnabled, ...enabled }} onAction={onAction} />);
  return onAction;
}

function open(title: string) {
  fireEvent.click(screen.getByRole('menuitem', { name: title }));
  return screen.getByRole('menu', { name: title });
}

/** メニューの項目（区切り線は "-"） */
function itemsOf(menu: HTMLElement) {
  return Array.from(menu.querySelectorAll('[role="menuitem"], [role="separator"]')).map((item) =>
    item.getAttribute('role') === 'separator' ? '-' : item.textContent,
  );
}

describe('MenuBar', () => {
  it('opens a recent file from Open Recent in the File menu', () => {
    const onAction = vi.fn();
    const onOpenRecent = vi.fn();
    renderInEnglish(
      <MenuBar
        enabled={allEnabled}
        recentFiles={['/models/Boiler.xml', '/other/Pump.xml']}
        onAction={onAction}
        onOpenRecent={onOpenRecent}
      />,
    );
    open('File');
    const openRecent = screen.getByRole('menuitem', { name: 'Open Recent' });
    expect(openRecent).toHaveAttribute('aria-haspopup', 'menu');
    expect(openRecent).toHaveAttribute('aria-expanded', 'false');
    // ポインタを載せるとファイルの一覧が開く
    fireEvent.mouseEnter(openRecent);
    expect(openRecent).toHaveAttribute('aria-expanded', 'true');
    const recent = screen.getByRole('menu', { name: 'Open Recent' });
    expect(itemsOf(recent)).toEqual(['Boiler.xml', 'Pump.xml', '-', 'Clear Menu']);
    expect(within(recent).getByRole('menuitem', { name: 'Pump.xml' })).toHaveAttribute(
      'title',
      '/other/Pump.xml',
    );
    fireEvent.click(within(recent).getByRole('menuitem', { name: 'Pump.xml' }));
    expect(onOpenRecent).toHaveBeenCalledWith('/other/Pump.xml');
    expect(screen.queryByRole('menu')).toBeNull();

    // クリックでも開き、「メニューを消去」で一覧を忘れる（ポインタを載せても一覧は閉じない）
    open('File');
    fireEvent.click(screen.getByRole('menuitem', { name: 'Open Recent' }));
    fireEvent.mouseEnter(screen.getByRole('menuitem', { name: 'Boiler.xml' }));
    fireEvent.mouseEnter(screen.getByRole('menuitem', { name: 'Clear Menu' }));
    fireEvent.click(screen.getByRole('menuitem', { name: 'Clear Menu' }));
    expect(onAction).toHaveBeenCalledWith('clearRecent');
    // 他の項目にポインタを移すと一覧は閉じる
    open('File');
    fireEvent.mouseEnter(screen.getByRole('menuitem', { name: 'Open Recent' }));
    fireEvent.mouseEnter(screen.getByRole('menuitem', { name: 'Save' }));
    expect(screen.queryByRole('menu', { name: 'Open Recent' })).toBeNull();
  });

  it('shows only a disabled Clear Menu without recent files', () => {
    renderMenuBar({ clearRecent: false });
    open('File');
    fireEvent.mouseEnter(screen.getByRole('menuitem', { name: 'Open Recent' }));
    const recent = screen.getByRole('menu', { name: 'Open Recent' });
    expect(itemsOf(recent)).toEqual(['Clear Menu']);
    expect(within(recent).getByRole('menuitem', { name: 'Clear Menu' })).toBeDisabled();
  });

  it('groups the operations into menus like the Mac menu bar', () => {
    renderMenuBar();
    const bar = screen.getByRole('menubar');
    expect(
      within(bar)
        .getAllByRole('menuitem')
        .map((item) => item.textContent),
    ).toEqual(['File', 'Edit', 'Model', 'Help']);
    expect(screen.queryByRole('menu')).toBeNull();

    expect(itemsOf(open('File'))).toEqual([
      'New…⌘N',
      'Open NodeSet…⌘O',
      'Open Recent',
      '-',
      'Save⌘S',
      'Save As…⇧⌘S',
      '-',
      'Import nodes…',
      'Export…',
      'Add from CSV…',
      'Open ModelDesign…',
      '-',
      'Compare…',
    ]);
    expect(itemsOf(open('Edit'))).toEqual([
      'Undo⌘Z',
      'Redo⇧⌘Z',
      '-',
      'Copy Nodes⌘C',
      'Paste Nodes⌘V',
      'Duplicate Nodes⌘D',
      'Delete Nodes⌫',
      '-',
      'Find Nodes⌘F',
    ]);
    expect(itemsOf(open('Model'))).toEqual([
      'Model info…',
      'Reference NodeSets…',
      'Search UA Cloud Library…',
      'Validation settings…',
      '-',
      'Open Network View',
      '-',
      'Export NodeId CSV…',
      'Assign NodeIds from CSV…',
    ]);
    expect(itemsOf(open('Help'))).toEqual(['NodeWeaver Help⇧⌘/', 'Open Sample NodeSet']);
  });

  it('runs the chosen operation and closes the menu', () => {
    const onAction = renderMenuBar();
    const file = screen.getByRole('menuitem', { name: 'File' });
    expect(file).toHaveAttribute('aria-haspopup', 'menu');
    expect(file).toHaveAttribute('aria-expanded', 'false');
    const menu = open('File');
    expect(file).toHaveAttribute('aria-expanded', 'true');
    const save = within(menu).getByRole('menuitem', { name: 'Save' });
    expect(save).toHaveAttribute('aria-keyshortcuts', 'Meta+S');
    fireEvent.click(save);
    expect(onAction).toHaveBeenCalledWith('save');
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('explains an item with its tooltip', () => {
    renderInEnglish(
      <MenuBar
        enabled={allEnabled}
        titles={{ pasteNodes: 'Paste under Boiler' }}
        onAction={vi.fn()}
      />,
    );
    const menu = open('Edit');
    expect(within(menu).getByRole('menuitem', { name: 'Paste Nodes' })).toHaveAttribute(
      'title',
      'Paste under Boiler',
    );
    expect(within(menu).getByRole('menuitem', { name: 'Undo' })).not.toHaveAttribute('title');
  });

  it('greys out operations that cannot be used now', () => {
    const onAction = renderMenuBar({ save: false, undo: false });
    const save = within(open('File')).getByRole('menuitem', { name: 'Save' });
    expect(save).toBeDisabled();
    fireEvent.click(save);
    expect(onAction).not.toHaveBeenCalled();
    expect(within(open('Edit')).getByRole('menuitem', { name: 'Undo' })).toBeDisabled();
    expect(screen.getByRole('menuitem', { name: 'Redo' })).toBeEnabled();
  });

  it('closes with the title, Escape or a click elsewhere, and follows the pointer between menus', () => {
    renderMenuBar();
    open('File');
    fireEvent.click(screen.getByRole('menuitem', { name: 'File' }));
    expect(screen.queryByRole('menu')).toBeNull();

    open('File');
    fireEvent.keyDown(screen.getByRole('menu', { name: 'File' }), { key: 'Escape' });
    expect(screen.queryByRole('menu')).toBeNull();

    open('File');
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole('menu')).toBeNull();

    // 開いている間は、ほかのメニューの名前に乗るとそのメニューに切り替わる
    fireEvent.mouseEnter(screen.getByRole('menuitem', { name: 'Edit' }));
    expect(screen.queryByRole('menu')).toBeNull();
    open('File');
    fireEvent.mouseEnter(screen.getByRole('menuitem', { name: 'Edit' }));
    expect(screen.getByRole('menu', { name: 'Edit' })).toBeInTheDocument();
    // メニューの中でのクリックでは閉じない
    fireEvent.mouseDown(screen.getByRole('menu', { name: 'Edit' }));
    expect(screen.getByRole('menu', { name: 'Edit' })).toBeInTheDocument();
  });

  it('is written in Japanese too', () => {
    renderInJapanese(<MenuBar enabled={allEnabled} onAction={vi.fn()} />);
    expect(
      within(screen.getByRole('menubar'))
        .getAllByRole('menuitem')
        .map((item) => item.textContent),
    ).toEqual(['ファイル', '編集', 'モデル', 'ヘルプ']);
    fireEvent.click(screen.getByRole('menuitem', { name: '編集' }));
    expect(screen.getByRole('menuitem', { name: 'ノードをコピー' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('menuitem', { name: 'ファイル' }));
    expect(screen.getByRole('menuitem', { name: '別名で保存…' })).toBeInTheDocument();
    fireEvent.mouseEnter(screen.getByRole('menuitem', { name: '最近使ったファイルを開く' }));
    expect(screen.getByRole('menuitem', { name: 'メニューを消去' })).toBeInTheDocument();
  });
});
