import {
  useDeferredValue,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
} from 'react';
import type { TreeItem, UANode } from '../types/nodeset';
import { nodeLabel } from './format';
import { allIndexes, filterTree, matchRange } from './treeFilter';
import { useI18n } from '../i18n/I18nProvider';
import { isImeKey } from '../shortcuts';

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
  /**
   * ノードをドラッグして別のノードの上に落としたとき。選んだノードをドラッグすれば選んだノードすべて、
   * そうでなければドラッグしたノードだけを `parentIndex` のノードの下へ移す。省略するとドラッグできない
   */
  onDropNodes?: (indexes: number[], parentIndex: number) => void;
}

/** ツリーの 1 行の高さ（px）。CSS の `.tree-row` と合わせる */
export const ROW_HEIGHT = 22;
/** 見えている範囲の前後に余分に描く行数 */
const OVERSCAN = 20;
/** マウスを押したままこれだけ（px）動かすとドラッグになる */
const DRAG_DISTANCE = 5;
/** 表示領域の高さが分からないとき（レイアウト前など）に仮に使う高さ（px） */
const FALLBACK_HEIGHT = 600;

/** 表示している 1 行 */
interface Row {
  item: TreeItem;
  level: number;
  /** 兄弟の中での位置（1 から） */
  position: number;
  /** 兄弟の数 */
  setSize: number;
}

/** 表示している行（上から順）。展開しているノードの子だけをたどる */
function shownRows(items: TreeItem[], expanded: ReadonlySet<number>): Row[] {
  const rows: Row[] = [];
  const visit = (siblings: TreeItem[], level: number) => {
    siblings.forEach((item, i) => {
      rows.push({ item, level, position: i + 1, setSize: siblings.length });
      if (item.children.length > 0 && expanded.has(item.index)) {
        visit(item.children, level + 1);
      }
    });
  };
  visit(items, 1);
  return rows;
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

/**
 * ノードの一覧が変わった後の、展開しているノードの NodeId。
 * NodeId を付け替えただけなら（ノードの数が同じで、元の NodeId が無くなったら）、同じ位置の新しい NodeId に移す
 */
function carryExpanded(
  expanded: ReadonlySet<string>,
  before: UANode[],
  after: UANode[],
): ReadonlySet<string> {
  if (before.length !== after.length) {
    return expanded;
  }
  const remaining = new Set(after.map((node) => node.nodeId));
  const renamed = before.flatMap((node, i) =>
    expanded.has(node.nodeId) && !remaining.has(node.nodeId) ? [after[i].nodeId] : [],
  );
  return renamed.length > 0 ? new Set([...expanded, ...renamed]) : expanded;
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
 * 検索語を入れると、一致したノードとその祖先だけを展開して表示する。
 * 大きな NodeSet でも軽く動くよう、見えている範囲の前後の行だけを描く
 */
export function NodeTree({
  nodes,
  tree,
  selectedIndex,
  selectedIndexes,
  onSelect,
  onSelectMany,
  onDropNodes,
}: NodeTreeProps) {
  const { t } = useI18n();
  const id = useId();
  const [query, setQuery] = useState('');
  // 入力を先に反映し、ツリーの絞り込みはその後で行う（大きな NodeSet でも入力が遅れない）
  const deferredQuery = useDeferredValue(query);
  // 編集でノードの位置（index）が変わってもずれないように、展開しているノードは NodeId で覚える
  const [expandedIds, setExpandedIds] = useState<ReadonlySet<string>>(
    () => new Set(tree.map((item) => nodes[item.index].nodeId)),
  );
  const [knownNodes, setKnownNodes] = useState(nodes);
  if (knownNodes !== nodes) {
    setKnownNodes(nodes);
    setExpandedIds(carryExpanded(expandedIds, knownNodes, nodes));
  }
  const expanded = useMemo<ReadonlySet<number>>(
    () => new Set(nodes.flatMap((node, index) => (expandedIds.has(node.nodeId) ? [index] : []))),
    [nodes, expandedIds],
  );
  const [viewport, setViewport] = useState({ top: 0, height: FALLBACK_HEIGHT });

  const scrollRef = useRef<HTMLDivElement>(null);
  /** 選択が変わってから、その行をまだスクロールして見せていない */
  const revealPending = useRef(false);
  /** キーボードで選んだ行に、まだフォーカスを移していない */
  const focusPending = useRef(false);
  /**
   * 押した行と位置、動かし始めていれば動かすノード（押していなければ null）。
   * WKWebView では HTML5 のドラッグ＆ドロップが始まらないため、マウスの押下・移動・離すで扱う
   */
  const drag = useRef<{ from: number; x: number; y: number; moving: number[] | null } | null>(null);
  const [dragging, setDragging] = useState(false);
  const [dropTarget, setDropTarget] = useState<number | null>(null);

  const filtered = useMemo(
    () => filterTree(nodes, tree, deferredQuery),
    [nodes, tree, deferredQuery],
  );
  const searching = deferredQuery.trim() !== '';
  const shownExpanded = useMemo<ReadonlySet<number>>(
    () => (searching ? new Set(allIndexes(filtered.tree)) : expanded),
    [searching, filtered, expanded],
  );
  const rows = useMemo(() => shownRows(filtered.tree, shownExpanded), [filtered, shownExpanded]);
  const selected: readonly number[] =
    selectedIndexes ?? (selectedIndex === null ? [] : [selectedIndex]);
  const selectedSet = new Set(selected);

  /** 表示領域の位置と高さを読み直す（高さが分からなければ仮の高さ） */
  const measure = () => {
    const element = scrollRef.current;
    if (element) {
      setViewport({ top: element.scrollTop, height: element.clientHeight || FALLBACK_HEIGHT });
    }
  };

  useLayoutEffect(() => {
    measure();
    const element = scrollRef.current;
    if (!element || typeof ResizeObserver === 'undefined') {
      return;
    }
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [rows.length > 0]);

  useEffect(() => {
    if (selectedIndex === null) {
      return;
    }
    revealPending.current = true;
    const ancestors = pathTo(tree, selectedIndex)
      .slice(0, -1)
      .map((index) => nodes[index].nodeId);
    setExpandedIds((current) =>
      ancestors.every((nodeId) => current.has(nodeId))
        ? current
        : new Set([...current, ...ancestors]),
    );
  }, [selectedIndex, tree]);

  // 選択した行が描かれたら見えるようにスクロールする。描く範囲の外なら、まずその行の辺りまで移る
  useEffect(() => {
    if (!revealPending.current || selectedIndex === null) {
      return;
    }
    const row = scrollRef.current?.querySelector(`[data-index="${selectedIndex}"] > .tree-row`);
    if (row) {
      revealPending.current = false;
      row.scrollIntoView({ block: 'nearest' });
      if (focusPending.current) {
        focusPending.current = false;
        row.querySelector<HTMLElement>('.tree-label')?.focus();
      }
      return;
    }
    const position = rows.findIndex((r) => r.item.index === selectedIndex);
    const element = scrollRef.current;
    if (position >= 0 && element) {
      const top = Math.max(0, position * ROW_HEIGHT - viewport.height / 2);
      element.scrollTop = top;
      setViewport((current) => ({ ...current, top }));
    }
  });

  // ツリーの外で離したらドラッグをやめる（行の上で離したときは行のハンドラが先に処理する）
  useEffect(() => {
    const cancel = () => {
      if (drag.current) {
        drag.current = null;
        setDragging(false);
        setDropTarget(null);
      }
    };
    window.addEventListener('mouseup', cancel);
    return () => window.removeEventListener('mouseup', cancel);
  }, []);

  if (tree.length === 0) {
    return <p className="placeholder">{t.noNodes}</p>;
  }

  const handleSearchKey = (event: KeyboardEvent<HTMLInputElement>) => {
    if (isImeKey(event.nativeEvent)) {
      return;
    }
    if (event.key === 'Enter' && filtered.matches.length > 0) {
      onSelect(filtered.matches[0]);
    } else if (event.key === 'Escape') {
      setQuery('');
    }
  };

  const handleLabelClick = (event: MouseEvent, index: number) => {
    if (onSelectMany && (event.metaKey || event.ctrlKey)) {
      onSelectMany(
        selectedSet.has(index) ? selected.filter((i) => i !== index) : [...selected, index],
      );
    } else if (onSelectMany && event.shiftKey) {
      const order = rows.map((row) => row.item.index);
      const from = selectedIndex === null ? -1 : order.indexOf(selectedIndex);
      const to = order.indexOf(index);
      const range = from < 0 ? [index] : order.slice(Math.min(from, to), Math.max(from, to) + 1);
      onSelectMany(from > to ? range.reverse() : range);
    } else {
      onSelect(index);
    }
  };

  /** ↑↓ で前後の行、→ で開くか最初の子、← で閉じるか親、Home / End で最初・最後の行を選ぶ */
  const handleTreeKey = (event: KeyboardEvent<HTMLUListElement>) => {
    const position = rows.findIndex((row) => row.item.index === selectedIndex);
    const current = position >= 0 ? rows[position] : null;
    let next: number | null = null;
    switch (event.key) {
      case 'ArrowDown':
        next = rows[current ? Math.min(position + 1, rows.length - 1) : 0].item.index;
        break;
      case 'ArrowUp':
        next = rows[current ? Math.max(position - 1, 0) : rows.length - 1].item.index;
        break;
      case 'Home':
        next = rows[0].item.index;
        break;
      case 'End':
        next = rows[rows.length - 1].item.index;
        break;
      case 'ArrowRight':
        if (current && current.item.children.length > 0) {
          if (shownExpanded.has(current.item.index)) {
            next = current.item.children[0].index;
          } else {
            toggle(current.item.index);
          }
        }
        break;
      case 'ArrowLeft':
        if (current) {
          if (!searching && current.item.children.length > 0 && expanded.has(current.item.index)) {
            toggle(current.item.index);
          } else {
            const path = pathTo(filtered.tree, current.item.index);
            next = path.length > 1 ? path[path.length - 2] : null;
          }
        }
        break;
      default:
        return;
    }
    event.preventDefault();
    if (next !== null && next !== selectedIndex) {
      focusPending.current = true;
      onSelect(next);
    }
  };

  /** `index` のノードを `moving` の新しい親にできるか（自分自身とその子孫は親にできない） */
  const canDropOn = (moving: number[], index: number) =>
    !pathTo(tree, index).some((ancestor) => moving.includes(ancestor));

  const handleMouseDown = (event: MouseEvent, index: number) => {
    if (event.button === 0 && !(event.metaKey || event.ctrlKey || event.shiftKey)) {
      drag.current = { from: index, x: event.clientX, y: event.clientY, moving: null };
    }
  };

  const handleMouseMove = (event: MouseEvent, index: number) => {
    const current = drag.current;
    if (!current) {
      return;
    }
    if (!current.moving) {
      // 少し動かしただけならクリックとして扱う
      const distance = Math.abs(event.clientX - current.x) + Math.abs(event.clientY - current.y);
      if (distance < DRAG_DISTANCE) {
        return;
      }
      current.moving = selectedSet.has(current.from) ? [...selected] : [current.from];
      setDragging(true);
    }
    setDropTarget(canDropOn(current.moving, index) ? index : null);
  };

  const handleMouseUp = (index: number) => {
    const moving = drag.current?.moving;
    endDrag();
    if (moving && canDropOn(moving, index)) {
      onDropNodes?.(moving, index);
    }
  };

  const endDrag = () => {
    drag.current = null;
    setDragging(false);
    setDropTarget(null);
  };

  const toggle = (index: number) => {
    const { nodeId } = nodes[index];
    setExpandedIds((current) => {
      const next = new Set(current);
      if (!next.delete(nodeId)) {
        next.add(nodeId);
      }
      return next;
    });
  };

  const first = Math.max(0, Math.floor(viewport.top / ROW_HEIGHT) - OVERSCAN);
  const last = Math.min(
    rows.length,
    Math.ceil((viewport.top + viewport.height) / ROW_HEIGHT) + OVERSCAN,
  );

  const renderRow = ({ item, level, position, setSize }: Row) => {
    const node = nodes[item.index];
    const label = nodeLabel(node);
    const hasChildren = item.children.length > 0;
    const isExpanded = shownExpanded.has(item.index);

    return (
      <li
        key={item.index}
        data-index={item.index}
        role="treeitem"
        aria-label={label}
        aria-level={level}
        aria-posinset={position}
        aria-setsize={setSize}
        aria-selected={selectedSet.has(item.index)}
        aria-expanded={hasChildren ? isExpanded : undefined}
      >
        <div
          className={dropTarget === item.index ? 'tree-row drop-target' : 'tree-row'}
          style={{ paddingLeft: `${(level - 1) * 16}px` }}
          {...(onDropNodes && {
            onMouseDown: (event: MouseEvent) => handleMouseDown(event, item.index),
            onMouseMove: (event: MouseEvent) => handleMouseMove(event, item.index),
            onMouseLeave: () => setDropTarget((target) => (target === item.index ? null : target)),
            onMouseUp: () => handleMouseUp(item.index),
          })}
        >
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
              <HighlightedLabel label={label} query={deferredQuery} />
            </span>
          </button>
        </div>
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
      {rows.length > 0 && (
        <div ref={scrollRef} className="node-tree-scroll" onScroll={measure}>
          <ul
            role="tree"
            aria-label={t.nodes}
            aria-multiselectable={onSelectMany ? true : undefined}
            className={dragging ? 'node-tree dragging' : 'node-tree'}
            tabIndex={-1}
            onKeyDown={handleTreeKey}
            style={{
              height: `${rows.length * ROW_HEIGHT}px`,
              paddingTop: `${first * ROW_HEIGHT}px`,
            }}
          >
            {rows.slice(first, last).map(renderRow)}
          </ul>
        </div>
      )}
    </div>
  );
}
