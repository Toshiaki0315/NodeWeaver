import { useEffect, useRef, useState } from 'react';
import type { MenuAction } from '../services/tauriClient';
import { useI18n } from '../i18n/I18nProvider';

type MenuId = 'file' | 'edit' | 'model' | 'help';

/** 「最近使ったファイルを開く」のサブメニューを置く場所 */
const RECENT = 'recent';

/** メニューと項目（`null` は区切り線）。macOS のメニューバー（Rust 側 `menu.rs`）と同じ並び */
const MENUS: readonly { id: MenuId; items: readonly (MenuAction | typeof RECENT | null)[] }[] = [
  {
    id: 'file',
    items: [
      'new',
      'open',
      RECENT,
      null,
      'save',
      'saveAs',
      null,
      'importNodes',
      'exportNodes',
      'addFromCsv',
      'openModelDesign',
      null,
      'compare',
    ],
  },
  {
    id: 'edit',
    items: ['undo', 'redo', null, 'copyNodes', 'pasteNodes', 'duplicate', 'remove', null, 'search'],
  },
  {
    id: 'model',
    items: [
      'modelInfo',
      'referenceNodeSets',
      'cloudLibrary',
      'validationOptions',
      null,
      'networkView',
      null,
      'exportNodeIds',
      'assignNodeIds',
    ],
  },
  { id: 'help', items: ['help', 'openSample'] },
];

/** 項目に添えて表示するショートカット（表示と `aria-keyshortcuts`） */
const SHORTCUTS: Partial<Record<MenuAction, { label: string; keys: string }>> = {
  new: { label: '⌘N', keys: 'Meta+N' },
  open: { label: '⌘O', keys: 'Meta+O' },
  save: { label: '⌘S', keys: 'Meta+S' },
  saveAs: { label: '⇧⌘S', keys: 'Shift+Meta+S' },
  undo: { label: '⌘Z', keys: 'Meta+Z' },
  redo: { label: '⇧⌘Z', keys: 'Shift+Meta+Z' },
  copyNodes: { label: '⌘C', keys: 'Meta+C' },
  pasteNodes: { label: '⌘V', keys: 'Meta+V' },
  duplicate: { label: '⌘D', keys: 'Meta+D' },
  remove: { label: '⌫', keys: 'Delete' },
  search: { label: '⌘F', keys: 'Meta+F' },
  help: { label: '⇧⌘/', keys: 'Shift+Meta+/' },
};

interface MenuBarProps {
  /** 操作ごとの、今使えるか */
  enabled: Record<MenuAction, boolean>;
  /** 項目のツールチップ（貼り付け先など、今の状態による説明） */
  titles?: Partial<Record<MenuAction, string>>;
  /** 最近使ったファイル（新しい順のパス） */
  recentFiles?: string[];
  onAction: (action: MenuAction) => void;
  /** 「最近使ったファイルを開く」でファイルが選ばれた */
  onOpenRecent?: (path: string) => void;
}

function fileName(path: string): string {
  return path.slice(Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1);
}

/** ウインドウ内のメニューバー。名前をクリックすると項目のドロップダウンが開く */
export function MenuBar({
  enabled,
  titles = {},
  recentFiles = [],
  onAction,
  onOpenRecent = () => {},
}: MenuBarProps) {
  const { t } = useI18n();
  const [openMenu, setOpenMenuState] = useState<MenuId | null>(null);
  /** 「最近使ったファイルを開く」のファイルの一覧を開いているか */
  const [recentOpen, setRecentOpen] = useState(false);
  const setOpenMenu = (menu: MenuId | null) => {
    setOpenMenuState(menu);
    setRecentOpen(false);
  };
  const barRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (openMenu === null) {
      return;
    }
    const closeOutside = (event: MouseEvent) => {
      if (!barRef.current?.contains(event.target as Node)) {
        setOpenMenu(null);
      }
    };
    document.addEventListener('mousedown', closeOutside);
    return () => document.removeEventListener('mousedown', closeOutside);
  }, [openMenu]);

  const choose = (action: MenuAction) => {
    setOpenMenu(null);
    onAction(action);
  };

  /** 操作の項目。`inSubmenu` でなければ、ポインタを載せるとサブメニューを閉じる */
  const actionItem = (action: MenuAction, inSubmenu = false) => (
    <button
      key={action}
      type="button"
      role="menuitem"
      className="menu-item"
      disabled={!enabled[action]}
      title={titles[action]}
      aria-keyshortcuts={SHORTCUTS[action]?.keys}
      onMouseEnter={inSubmenu ? undefined : () => setRecentOpen(false)}
      onClick={() => choose(action)}
    >
      <span>{t.menuItems[action]}</span>
      {SHORTCUTS[action] && (
        <span className="menu-shortcut" aria-hidden="true">
          {SHORTCUTS[action].label}
        </span>
      )}
    </button>
  );

  const recentMenu = (
    <div key={RECENT} className="menu-submenu">
      <button
        type="button"
        role="menuitem"
        className="menu-item menu-submenu-title"
        aria-haspopup="menu"
        aria-expanded={recentOpen}
        onMouseEnter={() => setRecentOpen(true)}
        onClick={() => setRecentOpen(!recentOpen)}
      >
        <span>{t.menuOpenRecent}</span>
      </button>
      {recentOpen && (
        <div className="menu-bar-dropdown menu-submenu-dropdown" role="menu" aria-label={t.menuOpenRecent}>
          {recentFiles.map((path) => (
            <button
              key={path}
              type="button"
              role="menuitem"
              className="menu-item"
              title={path}
              onClick={() => {
                setOpenMenu(null);
                onOpenRecent(path);
              }}
            >
              <span>{fileName(path)}</span>
            </button>
          ))}
          {recentFiles.length > 0 && <div role="separator" className="menu-separator" />}
          {actionItem('clearRecent', true)}
        </div>
      )}
    </div>
  );

  return (
    <div className="menu-bar" role="menubar" aria-label={t.menuBar} ref={barRef}>
      {MENUS.map(({ id, items }) => {
        const title = t.menuTitles[id];
        const isOpen = openMenu === id;
        return (
          <div key={id} className="menu-bar-menu">
            <button
              type="button"
              role="menuitem"
              className="menu-bar-title"
              aria-haspopup="menu"
              aria-expanded={isOpen}
              onClick={() => setOpenMenu(isOpen ? null : id)}
              onMouseEnter={() => openMenu !== null && setOpenMenu(id)}
            >
              {title}
            </button>
            {isOpen && (
              <div
                className="menu-bar-dropdown"
                role="menu"
                aria-label={title}
                onKeyDown={(event) => event.key === 'Escape' && setOpenMenu(null)}
              >
                {items.map((action, index) => {
                  if (action === null) {
                    return (
                      <div key={`separator-${index}`} role="separator" className="menu-separator" />
                    );
                  }
                  return action === RECENT ? recentMenu : actionItem(action);
                })}
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}
