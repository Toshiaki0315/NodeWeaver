import { describe, expect, it } from 'vitest';
import type { XYPosition } from '@xyflow/react';
import {
  clipToBox,
  EDGE_LABEL_LIMIT,
  flowElements,
  NODE_HEIGHT,
  NODE_WIDTH,
} from '../network/elements';
import { graph, OBJECTS, PUMP, pumpGraph, ROOT, SPEED, TYPES } from './networkFixtures';
import { BASE_OBJECT_TYPE } from './networkFixtures';

const at = (ids: string[]) =>
  new Map<string, XYPosition>(ids.map((id, index) => [id, { x: index * 200, y: 0 }]));

describe('flowElements', () => {
  const visible = new Set([ROOT, OBJECTS, PUMP, BASE_OBJECT_TYPE]);
  const positions = at([ROOT, OBJECTS, PUMP, BASE_OBJECT_TYPE]);

  it('makes a fixed-size node for each visible node', () => {
    const { nodes } = flowElements(pumpGraph, visible, positions, { language: 'ja' });
    expect(nodes.map((node) => node.id)).toEqual([ROOT, OBJECTS, BASE_OBJECT_TYPE, PUMP]);
    const root = nodes[0];
    expect(root).toMatchObject({
      type: 'network',
      position: { x: 0, y: 0 },
      width: NODE_WIDTH,
      height: NODE_HEIGHT,
      measured: { width: NODE_WIDTH, height: NODE_HEIGHT },
      data: {
        label: 'Root\n(ルート)',
        nodeClass: 'Object',
        own: false,
        hidden: 1,
        dimmed: false,
        selected: false,
      },
    });
    // 参照の線はノードの中心から出す
    expect(root.handles).toEqual([
      expect.objectContaining({ type: 'source', x: NODE_WIDTH / 2, y: NODE_HEIGHT / 2 }),
      expect.objectContaining({ type: 'target', x: NODE_WIDTH / 2, y: NODE_HEIGHT / 2 }),
    ]);
    const pump = nodes[3];
    expect(pump.data).toMatchObject({ label: 'Pump', own: true, hidden: 1 });
    expect(nodes[1].data.hidden).toBe(0);
  });

  it('skips a visible node that has no position yet', () => {
    const { nodes } = flowElements(pumpGraph, new Set([ROOT, TYPES]), positions, {
      language: 'en',
    });
    expect(nodes.map((node) => node.id)).toEqual([ROOT]);
  });

  it('draws the references between visible nodes in the style of their type', () => {
    const { edges, labelsHidden } = flowElements(pumpGraph, visible, positions, {
      language: 'en',
    });
    expect(labelsHidden).toBe(false);
    expect(edges.map((edge) => `${edge.source} ${String(edge.label)} ${edge.target}`)).toEqual([
      `${ROOT} Organizes ${OBJECTS}`,
      `${OBJECTS} Organizes ${PUMP}`,
      `${PUMP} HasTypeDefinition ${BASE_OBJECT_TYPE}`,
    ]);
    expect(new Set(edges.map((edge) => edge.id)).size).toBe(3);
    expect(edges[0]).toMatchObject({ type: 'network', style: { stroke: '#9ca3af', opacity: 1 } });
    expect(edges[2].style).toMatchObject({ stroke: '#8b5cf6', strokeDasharray: '2 4' });
  });

  it('uses a plain line for other reference types', () => {
    const g = graph(['A', 'B'], [['A', 'B', 'Controls']]);
    const { edges } = flowElements(g, new Set(['A', 'B']), at(['A', 'B']), { language: 'en' });
    expect(edges[0].style).toMatchObject({ stroke: '#94a3b8' });
    expect(edges[0].style?.strokeDasharray).toBeUndefined();
  });

  it('dims everything that is not connected to the selected node', () => {
    const { nodes, edges } = flowElements(pumpGraph, visible, positions, {
      language: 'en',
      selectedId: PUMP,
    });
    const dimmed = Object.fromEntries(nodes.map((node) => [node.id, node.data.dimmed]));
    expect(dimmed).toEqual({
      [ROOT]: true,
      [OBJECTS]: false,
      [BASE_OBJECT_TYPE]: false,
      [PUMP]: false,
    });
    expect(nodes.find((node) => node.id === PUMP)!.data.selected).toBe(true);
    expect(edges.map((edge) => edge.style?.opacity)).toEqual([0.15, 1, 1]);
  });

  it('hides the reference names when many references are shown', () => {
    const children = Array.from({ length: EDGE_LABEL_LIMIT + 1 }, (_, i) => `C${i}`);
    const g = graph(
      ['R', ...children],
      children.map((child) => ['R', child, 'HasComponent']),
    );
    const all = ['R', ...children];
    const { edges, labelsHidden } = flowElements(g, new Set(all), at(all), { language: 'en' });
    expect(labelsHidden).toBe(true);
    expect(edges.every((edge) => edge.label === undefined)).toBe(true);
  });

  it('does not count hidden children of nodes that are not shown', () => {
    const { nodes } = flowElements(pumpGraph, new Set([ROOT, OBJECTS, TYPES, PUMP, SPEED]), at([ROOT, OBJECTS, TYPES, PUMP, SPEED]), { language: 'en' });
    expect(nodes.every((node) => node.data.hidden === 0)).toBe(true);
  });
});

describe('clipToBox', () => {
  it('stops the line at the edge of the box around the target', () => {
    const right = clipToBox({ x: 0, y: 0 }, { x: 300, y: 0 });
    expect(right.y).toBe(0);
    expect(right.x).toBeLessThan(300 - NODE_WIDTH / 2);
    expect(right.x).toBeGreaterThan(300 - NODE_WIDTH);
    const below = clipToBox({ x: 0, y: 0 }, { x: 0, y: 300 });
    expect(below.x).toBe(0);
    expect(below.y).toBeLessThan(300 - NODE_HEIGHT / 2);
    expect(below.y).toBeGreaterThan(300 - NODE_HEIGHT * 2);
  });

  it('leaves the point alone when the nodes overlap', () => {
    expect(clipToBox({ x: 5, y: 5 }, { x: 5, y: 5 })).toEqual({ x: 5, y: 5 });
    expect(clipToBox({ x: 0, y: 0 }, { x: 10, y: 0 })).toEqual({ x: 10, y: 0 });
  });
});
