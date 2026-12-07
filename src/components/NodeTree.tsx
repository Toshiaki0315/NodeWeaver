import { useEffect, useId, useRef, useState, type KeyboardEvent, type MouseEvent } from 'react';
import type { TreeItem, UANode } from '../types/nodeset';
import { nodeLabel } from './format';
import { allIndexes, filterTree, matchRange } from './treeFilter';
import { useI18n } from '../i18n/I18nProvider';

interface NodeTreeProps {
  nodes: UANode[];
  tree: TreeItem[];
  /** 操作の対象になる（最後に選んだ）ノード */
  selectedIndex: number | null;
  /** 複数選択しているときの、選んだノードすべて（省略時は `selectedIndex` だけ） */
  selectedIndexes?: readonly number[];
  onSelect: (index: number) => void;
  /**
   * ⌘ / Ctrl クリック（追加・解除）と Shift クリック（範囲）で選び直したノード。
   * 最後の要素が操作の対象になる。省略すると複数選択できない
   */
  onSelectMany?: (indexes: number[]) => void;
}

/** 表示している行の index（上から順） */
function shownRows(items: TreeItem[], expanded: ReadonlySet<number>): number[] {
  return items.flatMap((item) => [
    item.index,
    ...(expanded.has(item.index) ? shownRows(item.children, expanded) : []),
  ]);
}

/** `target` までの index の経路（見つからなければ空配列） */
function pathTo(items: TreeItem[], target: number): number[] {
  for (const item of items) {
    if (item.index === target) {
      return [item.index];
    }
    const rest = pathTo(item.children, target);
    if (rest.length > 0) {
      return [item.index, ...rest];
    }
  }
  return [];
}

/** 表示名のうち検索語に一致した部分を強調する */
function HighlightedLabel({ label, query }: { label: string; query: string }) {
  const range = matchRange(label, query);
  if (!range) {
    return <>{label}</>;
  }
  const [start, end] = range;
  return (
    <>
      {label.slice(0, start)}
      <mark>{label.slice(start, end)}</mark>
      {label.slice(end)}
    </>
  );
}

/**
 * 階層参照に基づくノードツリー。ルートのみ初期展開し、選択ノードの祖先は自動で展開してその行までスクロールする。
 * 検索語を入れると、一致したノードとその祖先だけを展開して表示する
 */
export function NodeTree({
  nodes,
  tree,
  selectedIndex,
  selectedIndexes,
  onSelect,
  onSelectMany,
}: NodeTreeProps) {
  const { t } = useI18n();
  const id = useId();
  const [query, setQuery] = useState('');
  const [expanded, setExpanded] = useState<ReadonlySet<number>>(
    () => new Set(tree.map((item) => item.index)),
  );

  const treeRef = useRef<HTMLUListElement>(null);
  /** 選択が変わってから、その行をまだスクロールして見せていない */
  const revealPending = useRef(false);

  useEffect(() => {
    if (selectedIndex === null) {
      return;
    }
    revealPending.current = true;
    const ancestors = pathTo(tree, selectedIndex).slice(0, -1);
    setExpanded((current) =>
      ancestors.every((index) => current.has(index))
        ? current
        : new Set([...current, ...ancestors]),
    );
  }, [selectedIndex, tree]);

  // 祖先を展開して選択した行が描かれたら、その行が見えるようにスクロールする
  useEffect(() => {
    const row = treeRef.current?.querySelector('[aria-selected="true"] > .tree-row');
    if (revealPending.current && row) {
      revealPending.current = false;
      row.scrollIntoView({ block: 'nearest' });
    }
  });

  if (tree.length === 0) {
    return <p className="placeholder">{t.noNodes}</p>;
  }

  const filtered = filterTree(nodes, tree, query);
  const searching = query.trim() !== '';
  const shownExpanded: ReadonlySet<number> = searching
    ? new Set(allIndexes(filtered.tree))
    : expanded;

  const handleSearchKey = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'Enter' && filtered.matches.length > 0) {
      onSelect(filtered.matches[0]);
    } else if (event.key === 'Escape') {
      setQuery('');
    }
  };

  const selected: readonly number[] =
    selectedIndexes ?? (selectedIndex === null ? [] : [selectedIndex]);

  const handleLabelClick = (event: MouseEvent, index: number) => {
    if (onSelectMany && (event.metaKey || event.ctrlKey)) {
      onSelectMany(
        selected.includes(index) ? selected.filter((i) => i !== index) : [...selected, index],
      );
    } else if (onSelectMany && event.shiftKey) {
      const rows = shownRows(filtered.tree, shownExpanded);
      const from = selectedIndex === null ? -1 : rows.indexOf(selectedIndex);
      const to = rows.indexOf(index);
      const range = from < 0 ? [index] : rows.slice(Math.min(from, to), Math.max(from, to) + 1);
      onSelectMany(from > to ? range.reverse() : range);
    } else {
      onSelect(index);
    }
  };

  const toggle = (index: number) => {
    setExpanded((current) => {
      const next = new Set(current);
      if (!next.delete(index)) {
        next.add(index);
      }
      return next;
    });
  };

  const renderItem = (item: TreeItem, level: number) => {
    const node = nodes[item.index];
    const label = nodeLabel(node);
    const hasChildren = item.children.length > 0;
    const isExpanded = shownExpanded.has(item.index);

    return (
      <li
        key={item.index}
        role="treeitem"
        aria-label={label}
        aria-level={level}
        aria-selected={selected.includes(item.index)}
        aria-expanded={hasChildren ? isExpanded : undefined}
      >
        <div className="tree-row" style={{ paddingLeft: `${(level - 1) * 16}px` }}>
          {hasChildren ? (
            <button
              type="button"
              className="tree-toggle"
              aria-label={isExpanded ? t.collapse(label) : t.expand(label)}
              disabled={searching}
              onClick={() => toggle(item.index)}
            >
              {isExpanded ? '▾' : '▸'}
            </button>
          ) : (
            <span className="tree-toggle" aria-hidden="true" />
          )}
          <button
            type="button"
            className="tree-label"
            aria-label={t.select(label)}
            onClick={(event) => handleLabelClick(event, item.index)}
          >
            <span className="node-class">{node.nodeClass}</span>
            <span className="tree-label-text">
              <HighlightedLabel label={label} query={query} />
            </span>
          </button>
        </div>
        {hasChildren && isExpanded && (
          <ul role="group">{item.children.map((child) => renderItem(child, level + 1))}</ul>
        )}
      </li>
    );
  };

  return (
    <div className="node-tree-pane">
      <div className="node-search">
        <input
          id={`${id}-search`}
          type="search"
          aria-label={t.searchNodes}
          placeholder={t.searchPlaceholder}
          autoComplete="off"
          autoCorrect="off"
          autoCapitalize="off"
          spellCheck={false}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={handleSearchKey}
        />
        {searching && (
          <p role="status" className="search-result">
            {filtered.matches.length > 0 ? t.matchCount(filtered.matches.length) : t.noMatches}
          </p>
        )}
      </div>
      {filtered.tree.length > 0 && (
        <ul
          ref={treeRef}
          role="tree"
          aria-label={t.nodes}
          aria-multiselectable={onSelectMany ? true : undefined}
          className="node-tree"
        >
          {filtered.tree.map((item) => renderItem(item, 1))}
        </ul>
      )}
    </div>
  );
}
