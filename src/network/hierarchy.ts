import type { NetworkGraph } from '../types/network';

const childrenCache = new WeakMap<NetworkGraph, Map<string, string[]>>();

/** 階層参照でたどれる子（重複なし、参照の並び順） */
export function hierarchicalChildren(graph: NetworkGraph): Map<string, string[]> {
  const cached = childrenCache.get(graph);
  if (cached) return cached;
  const children = new Map<string, string[]>();
  for (const edge of graph.edges) {
    if (!edge.hierarchical) continue;
    const list = children.get(edge.source) ?? [];
    if (!list.includes(edge.target)) list.push(edge.target);
    children.set(edge.source, list);
  }
  childrenCache.set(graph, children);
  return children;
}

/** ルートと、展開されたノードの子をたどって見えるノードを求める（循環しても止まる） */
export function visibleNodeIds(
  graph: NetworkGraph,
  roots: readonly string[],
  expanded: ReadonlySet<string>,
): Set<string> {
  const children = hierarchicalChildren(graph);
  const visible = new Set<string>(roots);
  const queue = [...roots];
  const walked = new Set<string>();
  for (let i = 0; i < queue.length; i += 1) {
    const id = queue[i];
    if (walked.has(id) || !expanded.has(id)) continue;
    walked.add(id);
    for (const child of children.get(id) ?? []) {
      visible.add(child);
      queue.push(child);
    }
  }
  return visible;
}

/** 見えているノードごとの、隠れている子の数（0 は含めない） */
export function hiddenChildrenCounts(
  graph: NetworkGraph,
  visible: ReadonlySet<string>,
): Map<string, number> {
  const counts = new Map<string, number>();
  for (const [id, children] of hierarchicalChildren(graph)) {
    if (!visible.has(id)) continue;
    const hidden = children.filter((child) => !visible.has(child)).length;
    if (hidden > 0) counts.set(id, hidden);
  }
  return counts;
}

/** ルートから対象の親までの祖先。ルート自身なら空、たどり着けなければ null */
export function findAncestorPath(
  graph: NetworkGraph,
  roots: ReadonlySet<string>,
  target: string,
): string[] | null {
  if (roots.has(target)) return [];
  const children = hierarchicalChildren(graph);
  const parentOf = new Map<string, string | null>();
  const queue = [...roots];
  for (const root of roots) parentOf.set(root, null);
  for (let i = 0; i < queue.length; i += 1) {
    const id = queue[i];
    for (const child of children.get(id) ?? []) {
      if (parentOf.has(child)) continue;
      parentOf.set(child, id);
      if (child === target) {
        const path: string[] = [];
        for (let at: string | null = id; at !== null; at = parentOf.get(at) ?? null) {
          path.unshift(at);
        }
        return path;
      }
      queue.push(child);
    }
  }
  return null;
}

/** 展開と折り畳みを切り替える。折り畳みで隠れたノードの展開も忘れる */
export function toggleExpanded(
  graph: NetworkGraph,
  roots: readonly string[],
  expanded: ReadonlySet<string>,
  id: string,
): Set<string> {
  const next = new Set(expanded);
  if (!next.has(id)) {
    next.add(id);
    return next;
  }
  next.delete(id);
  const visible = visibleNodeIds(graph, roots, next);
  return new Set([...next].filter((other) => visible.has(other)));
}

/** ノードが見えるように祖先を展開する。どのルートからも届かなければ追加のルートにする */
export function reveal(
  graph: NetworkGraph,
  roots: readonly string[],
  extraRoots: readonly string[],
  expanded: ReadonlySet<string>,
  id: string,
): { expanded: Set<string>; extraRoots: string[] } {
  const path = findAncestorPath(graph, new Set([...roots, ...extraRoots]), id);
  if (path === null) return { expanded: new Set(expanded), extraRoots: [...extraRoots, id] };
  return { expanded: new Set([...expanded, ...path]), extraRoots: [...extraRoots] };
}

/** ノード自身と、参照でつながっている見えているノード */
export function neighborsOf(
  graph: NetworkGraph,
  visible: ReadonlySet<string>,
  id: string,
): Set<string> {
  const neighbors = new Set([id]);
  for (const edge of graph.edges) {
    if (edge.source === id && visible.has(edge.target)) neighbors.add(edge.target);
    if (edge.target === id && visible.has(edge.source)) neighbors.add(edge.source);
  }
  return neighbors;
}
