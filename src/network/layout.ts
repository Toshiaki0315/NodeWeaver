import type { XYPosition } from '@xyflow/react';
import type { NetworkGraph } from '../types/network';
import { hierarchicalChildren } from './hierarchy';

export type Positions = Map<string, XYPosition>;

/** 一度に増えたノードがこれより多ければ、足すのではなく全体を並べ直す */
export const INCREMENTAL_LIMIT = 60;
/** 子がこれより多いノードがあれば、段ではなく同心円に並べる */
const FAN_LIMIT = 15;
const COLUMN = 220;
const ROW = 140;
const RING = 260;
const ARC_RADIUS = 220;
const ARC_STEP = 0.5;
const ARC_MAX_SPREAD = (Math.PI * 8) / 9;
const ORPHAN_ROW = 100;

interface Tree {
  root: string;
  children: Map<string, string[]>;
}

/** 見えているノードを、ルートから幅優先でたどった木に分ける（届かないノードはルートにする） */
function spanningTrees(
  graph: NetworkGraph,
  visible: ReadonlySet<string>,
  roots: readonly string[],
): Tree[] {
  const all = hierarchicalChildren(graph);
  const visited = new Set<string>();
  const trees: Tree[] = [];
  const starts = [...roots.filter((root) => visible.has(root)), ...visible];
  for (const start of starts) {
    if (visited.has(start)) continue;
    visited.add(start);
    const children = new Map<string, string[]>();
    const queue = [start];
    for (let i = 0; i < queue.length; i += 1) {
      const id = queue[i];
      const own = (all.get(id) ?? []).filter((child) => visible.has(child) && !visited.has(child));
      for (const child of own) visited.add(child);
      children.set(id, own);
      queue.push(...own);
    }
    trees.push({ root: start, children });
  }
  return trees;
}

/** 段に並べる（葉を左から順に置き、親は子の中央） */
function layoutTiers(trees: Tree[]): Positions {
  const positions: Positions = new Map();
  let slot = 0;
  for (const tree of trees) {
    const place = (id: string, depth: number): number => {
      const children = tree.children.get(id)!;
      let x: number;
      if (children.length === 0) {
        x = slot * COLUMN;
        slot += 1;
      } else {
        const xs = children.map((child) => place(child, depth + 1));
        x = (xs[0] + xs[xs.length - 1]) / 2;
      }
      positions.set(id, { x, y: depth * ROW });
      return x;
    };
    place(tree.root, 0);
  }
  return positions;
}

/** 同心円に並べる（ルートを中心に、深さごとの円） */
function layoutRings(trees: Tree[]): Positions {
  const positions: Positions = new Map();
  let left = 0;
  for (const tree of trees) {
    const levels: string[][] = [];
    for (let level = [tree.root]; level.length > 0; ) {
      levels.push(level);
      level = level.flatMap((id) => tree.children.get(id)!);
    }
    const radii: number[] = [0];
    for (let depth = 1; depth < levels.length; depth += 1) {
      const fit = (levels[depth].length * COLUMN) / (2 * Math.PI);
      radii.push(Math.max(radii[depth - 1] + RING, fit));
    }
    const reach = radii[radii.length - 1];
    const center = { x: left + reach, y: 0 };
    left = center.x + reach + COLUMN;
    levels.forEach((level, depth) => {
      level.forEach((id, index) => {
        const angle = (2 * Math.PI * index) / level.length - Math.PI / 2;
        positions.set(id, {
          x: center.x + radii[depth] * Math.cos(angle),
          y: center.y + radii[depth] * Math.sin(angle),
        });
      });
    });
  }
  return positions;
}

/** 見えているノードをすべて並べ直す */
export function layoutAll(
  graph: NetworkGraph,
  visible: ReadonlySet<string>,
  roots: readonly string[],
): Positions {
  const trees = spanningTrees(graph, visible, roots);
  const wide = trees.some((tree) =>
    [...tree.children.values()].some((children) => children.length > FAN_LIMIT),
  );
  return wide ? layoutRings(trees) : layoutTiers(trees);
}

/**
 * 既存のノードは動かさず、新しく見えたノードだけを置く。
 * 親が置かれていれば、既存ノードの重心から見て親の向こう側に弧を描いて並べる。
 */
export function placeNewNodes(
  graph: NetworkGraph,
  visible: ReadonlySet<string>,
  added: ReadonlySet<string>,
  existing: ReadonlyMap<string, XYPosition>,
): Positions {
  const children = hierarchicalChildren(graph);
  const positions: Positions = new Map(existing);
  const placed = [...existing.values()];
  const centroid =
    placed.length === 0
      ? null
      : {
          x: placed.reduce((sum, p) => sum + p.x, 0) / placed.length,
          y: placed.reduce((sum, p) => sum + p.y, 0) / placed.length,
        };
  const left = Math.min(0, ...placed.map((p) => p.x)) - COLUMN;
  const top = Math.min(0, ...placed.map((p) => p.y)) + 120;
  const pending = new Set(added);
  let orphans = 0;

  const fanOut = (parent: string): boolean => {
    const fresh = (children.get(parent) ?? []).filter(
      (child) => pending.has(child) && visible.has(child),
    );
    if (fresh.length === 0) return false;
    const at = positions.get(parent)!;
    const dx = centroid ? at.x - centroid.x : 0;
    const dy = centroid ? at.y - centroid.y : 0;
    const base = Math.hypot(dx, dy) < 1 ? Math.PI / 2 : Math.atan2(dy, dx);
    const step = Math.min(ARC_STEP, ARC_MAX_SPREAD / fresh.length);
    const radius = Math.max(ARC_RADIUS, (COLUMN * 0.8) / step);
    fresh.forEach((child, index) => {
      const angle = base + (index - (fresh.length - 1) / 2) * step;
      positions.set(child, {
        x: at.x + radius * Math.cos(angle),
        y: at.y + radius * Math.sin(angle),
      });
      pending.delete(child);
    });
    return true;
  };

  while (pending.size > 0) {
    let progressed = false;
    for (const parent of [...positions.keys()]) {
      if (fanOut(parent)) progressed = true;
    }
    if (progressed) continue;
    const [orphan] = pending;
    positions.set(orphan, { x: left, y: top + orphans * ORPHAN_ROW });
    pending.delete(orphan);
    orphans += 1;
  }
  return positions;
}

export interface Placement {
  /** global: 全体を並べ直した / incremental: 新しいノードだけ置いた / none: 増えていない */
  mode: 'global' | 'incremental' | 'none';
  positions: Positions;
}

/** 見えるノードが変わったあとの配置を決める */
export function nextPositions(
  graph: NetworkGraph,
  visible: ReadonlySet<string>,
  roots: readonly string[],
  before: ReadonlyMap<string, XYPosition>,
  relayout: boolean,
): Placement {
  const kept: Positions = new Map([...before].filter(([id]) => visible.has(id)));
  const added = new Set([...visible].filter((id) => !kept.has(id)));
  if (relayout || kept.size === 0 || added.size > INCREMENTAL_LIMIT) {
    return { mode: 'global', positions: layoutAll(graph, visible, roots) };
  }
  if (added.size === 0) return { mode: 'none', positions: kept };
  return { mode: 'incremental', positions: placeNewNodes(graph, visible, added, kept) };
}
