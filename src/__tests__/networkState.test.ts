import { describe, expect, it } from 'vitest';
import {
  collapseAll,
  expandAll,
  expandAllSize,
  moveNode,
  openGraph,
  relayout,
  revealNode,
  toggleNode,
} from '../network/state';
import { graph, OBJECTS, PUMP, pumpGraph, ROOT, SPEED, TYPES } from './networkFixtures';
import { BASE_OBJECT_TYPE } from './networkFixtures';

describe('network state', () => {
  it('opens with the only root expanded and everything placed', () => {
    const state = openGraph(pumpGraph);
    expect(state.visible).toEqual(new Set([ROOT, OBJECTS, TYPES]));
    expect(state.expanded).toEqual(new Set([ROOT]));
    expect([...state.positions.keys()].sort()).toEqual([ROOT, OBJECTS, TYPES].sort());
    expect(state.layoutCount).toBe(1);
  });

  it('opens with several roots collapsed', () => {
    const state = openGraph(graph(['A', 'B', 'C'], [['A', 'C', 'HasComponent']], ['A', 'B']));
    expect(state.visible).toEqual(new Set(['A', 'B']));
    expect(state.expanded.size).toBe(0);
  });

  it('expands and collapses a node, placing the new nodes without moving the others', () => {
    const opened = openGraph(pumpGraph);
    const expanded = toggleNode(opened, OBJECTS);
    expect(expanded.visible.has(PUMP)).toBe(true);
    expect(expanded.positions.get(ROOT)).toEqual(opened.positions.get(ROOT));
    expect(expanded.positions.has(PUMP)).toBe(true);
    expect(expanded.layoutCount).toBe(1);
    expect(opened.placed).toEqual([]);
    expect(expanded.placed).toEqual([PUMP]);
    const collapsed = toggleNode(expanded, OBJECTS);
    expect(collapsed.visible.has(PUMP)).toBe(false);
    expect(collapsed.positions.has(PUMP)).toBe(false);
    expect(collapsed.placed).toEqual([]);
  });

  it('leaves the state alone when a node without children is toggled', () => {
    const opened = openGraph(pumpGraph);
    expect(toggleNode(opened, TYPES)).toBe(opened);
  });

  it('reveals a node by expanding its ancestors', () => {
    const state = revealNode(openGraph(pumpGraph), SPEED);
    expect(state.visible.has(SPEED)).toBe(true);
    expect(state.expanded).toEqual(new Set([ROOT, OBJECTS, PUMP]));
    expect(state.extraRoots).toEqual([]);
  });

  it('reveals a node no root reaches as an extra root', () => {
    const state = revealNode(openGraph(pumpGraph), BASE_OBJECT_TYPE);
    expect(state.extraRoots).toEqual([BASE_OBJECT_TYPE]);
    expect(state.visible.has(BASE_OBJECT_TYPE)).toBe(true);
    expect(state.positions.has(BASE_OBJECT_TYPE)).toBe(true);
  });

  it('expands everything, and says how many nodes that shows', () => {
    expect(expandAllSize(pumpGraph)).toBe(5);
    const state = expandAll(openGraph(pumpGraph));
    expect(state.visible).toEqual(new Set([ROOT, OBJECTS, TYPES, PUMP, SPEED]));
    expect(state.layoutCount).toBe(2);
  });

  it('collapses everything back to the roots', () => {
    const state = collapseAll(revealNode(revealNode(openGraph(pumpGraph), SPEED), BASE_OBJECT_TYPE));
    expect(state.visible).toEqual(new Set([ROOT]));
    expect(state.extraRoots).toEqual([]);
    expect(state.expanded.size).toBe(0);
  });

  it('rearranges and moves nodes', () => {
    const opened = openGraph(pumpGraph);
    const moved = moveNode(opened, ROOT, { x: 999, y: 999 });
    expect(moved.positions.get(ROOT)).toEqual({ x: 999, y: 999 });
    expect(moved.layoutCount).toBe(1);
    const again = relayout(moved);
    expect(again.positions.get(ROOT)).toEqual(opened.positions.get(ROOT));
    expect(again.layoutCount).toBe(2);
  });

  it('keeps what was expanded and placed when the graph is loaded again', () => {
    const before = moveNode(
      revealNode(revealNode(openGraph(pumpGraph), SPEED), BASE_OBJECT_TYPE),
      PUMP,
      { x: 7, y: 7 },
    );
    const without = (id: string) => ({
      ...pumpGraph,
      nodes: pumpGraph.nodes.filter((node) => node.id !== id),
      edges: pumpGraph.edges.filter((edge) => edge.source !== id && edge.target !== id),
    });
    const same = openGraph({ ...pumpGraph }, before);
    expect(same.visible).toEqual(before.visible);
    expect(same.positions.get(PUMP)).toEqual({ x: 7, y: 7 });
    expect(same.layoutCount).toBe(before.layoutCount);

    const fewer = openGraph(without(BASE_OBJECT_TYPE), before);
    expect(fewer.extraRoots).toEqual([]);
    expect(fewer.visible.has(BASE_OBJECT_TYPE)).toBe(false);
    const noPump = openGraph(without(PUMP), before);
    expect(noPump.expanded).toEqual(new Set([ROOT, OBJECTS]));
    expect(noPump.visible.has(SPEED)).toBe(false);
  });
});
