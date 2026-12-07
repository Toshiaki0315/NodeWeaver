import { useEffect, useRef, useState } from 'react';
import type { MenuAction } from '../services/tauriClient';
import { useI18n } from '../i18n/I18nProvider';

type MenuId = 'file' | 'edit' | 'model' | 'help';

/** メニューと項目（`null` は区切り線）。macOS のメニューバー（Rust 側 `menu.rs`）と同じ並び */
const MENUS: readonly { id: MenuId; items: readonly (MenuAction | null)[] }[] = [
  {
    id: 'file',
    items: [
      'new',
      'open',
      null,
      'save',
      'saveAs',
      null,
      'importNodes',
      'exportNodes',
      'addFromCsv',
      null,
      'compare',
    ],
  },
  {
    id: 'edit',
    items: ['undo', 'redo', null, 'copyNodes', 'pasteNodes', 'duplicate', 'remove', null, 'search'],
  },
  { id: 'model', items: ['modelInfo', 'referenceNodeSets'] },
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
  onAction: (action: MenuAction) => void;
}

/** ウインドウ内のメニューバー。名前をクリックすると項目のドロップダウンが開く */
export function MenuBar({ enabled, titles = {}, onAction }: MenuBarProps) {
  const { t } = useI18n();
  const [openMenu, setOpenMenu] = useState<MenuId | null>(null);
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
                {items.map((action, index) =>
                  action === null ? (
                    <div key={`separator-${index}`} role="separator" className="menu-separator" />
                  ) : (
                    <button
                      key={action}
                      type="button"
                      role="menuitem"
                      className="menu-item"
                      disabled={!enabled[action]}
                      title={titles[action]}
                      aria-keyshortcuts={SHORTCUTS[action]?.keys}
                      onClick={() => choose(action)}
                    >
                      <span>{t.menuItems[action]}</span>
                      {SHORTCUTS[action] && (
                        <span className="menu-shortcut" aria-hidden="true">
                          {SHORTCUTS[action].label}
                        </span>
                      )}
                    </button>
                  ),
                )}
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}
