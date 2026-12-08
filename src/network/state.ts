import type { XYPosition } from '@xyflow/react';
import type { NetworkGraph } from '../types/network';
import { hierarchicalChildren, reveal, toggleExpanded, visibleNodeIds } from './hierarchy';
import { nextPositions, type Positions } from './layout';

/** ネットワーク図の表示状態 */
export interface NetworkState {
  graph: NetworkGraph;
  /** 検索などで表示した、どのルートからも届かないノード */
  extraRoots: string[];
  expanded: Set<string>;
  visible: Set<string>;
  positions: Positions;
  /** 全体を並べ直した回数（変わったら図を画面に収め直す） */
  layoutCount: number;
  /** 直前の操作で、ほかのノードを動かさずに置いたノード（画面の外なら図を収め直す） */
  placed: string[];
}

type Pending = Omit<NetworkState, 'visible' | 'placed'>;

const rootsOf = (state: Pending) => [...state.graph.roots, ...state.extraRoots];

/** 見えるノードと配置を求め直す */
function settle(state: Pending, relayoutAll: boolean): NetworkState {
  const roots = rootsOf(state);
  const visible = visibleNodeIds(state.graph, roots, state.expanded);
  const { mode, positions } = nextPositions(
    state.graph,
    visible,
    roots,
    state.positions,
    relayoutAll,
  );
  return {
    ...state,
    visible,
    positions,
    layoutCount: state.layoutCount + (mode === 'global' ? 1 : 0),
    placed:
      mode === 'incremental' ? [...positions.keys()].filter((id) => !state.positions.has(id)) : [],
  };
}

/**
 * 図のデータを表示する。前の状態を渡すと、残っているノードの展開と位置を引き継ぐ。
 * 最初は、ルートが 1 つならその子まで表示する
 */
export function openGraph(graph: NetworkGraph, previous?: NetworkState): NetworkState {
  if (!previous) {
    const expanded = new Set(graph.roots.length === 1 ? graph.roots : []);
    return settle({ graph, extraRoots: [], expanded, positions: new Map(), layoutCount: 0 }, false);
  }
  const ids = new Set(graph.nodes.map((node) => node.id));
  return settle(
    {
      graph,
      extraRoots: previous.extraRoots.filter((id) => ids.has(id)),
      expanded: new Set([...previous.expanded].filter((id) => ids.has(id))),
      positions: previous.positions,
      layoutCount: previous.layoutCount,
    },
    false,
  );
}

/** 子のあるノードの展開と折り畳みを切り替える */
export function toggleNode(state: NetworkState, id: string): NetworkState {
  if (!hierarchicalChildren(state.graph).has(id)) return state;
  const expanded = toggleExpanded(state.graph, rootsOf(state), state.expanded, id);
  return settle({ ...state, expanded }, false);
}

/** ノードが見えるようにする */
export function revealNode(state: NetworkState, id: string): NetworkState {
  const next = reveal(state.graph, state.graph.roots, state.extraRoots, state.expanded, id);
  return settle({ ...state, ...next }, false);
}

const allParents = (graph: NetworkGraph) => new Set(hierarchicalChildren(graph).keys());

/** すべて展開したときに見えるノードの数 */
export function expandAllSize(graph: NetworkGraph): number {
  return visibleNodeIds(graph, graph.roots, allParents(graph)).size;
}

export function expandAll(state: NetworkState): NetworkState {
  return settle({ ...state, expanded: allParents(state.graph) }, true);
}

/** ルートだけの表示に戻す */
export function collapseAll(state: NetworkState): NetworkState {
  return settle({ ...state, expanded: new Set(), extraRoots: [] }, true);
}

/** 見えているノードを並べ直す */
export function relayout(state: NetworkState): NetworkState {
  return settle(state, true);
}

/** ドラッグしたノードの位置を覚える */
export function moveNode(state: NetworkState, id: string, position: XYPosition): NetworkState {
  return { ...state, positions: new Map(state.positions).set(id, position) };
}
