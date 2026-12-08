import { describe, expect, it } from 'vitest';
import type { XYPosition } from '@xyflow/react';
import { INCREMENTAL_LIMIT, layoutAll, nextPositions, placeNewNodes } from '../network/layout';
import { graph } from './networkFixtures';

const distance = (a: XYPosition, b: XYPosition) => Math.hypot(a.x - b.x, a.y - b.y);

describe('layoutAll', () => {
  it('puts children below their parent and centers the parent over them', () => {
    const g = graph(
      ['R', 'A', 'B', 'C', 'T'],
      [
        ['R', 'A', 'HasComponent'],
        ['R', 'B', 'HasComponent'],
        ['A', 'C', 'HasComponent'],
        ['A', 'T', 'HasTypeDefinition'],
      ],
    );
    const positions = layoutAll(g, new Set(['R', 'A', 'B', 'C']), ['R']);
    const at = (id: string) => positions.get(id)!;
    expect([...positions.keys()].sort()).toEqual(['A', 'B', 'C', 'R']);
    expect(at('A').y).toBeGreaterThan(at('R').y);
    expect(at('A').y).toBe(at('B').y);
    expect(at('C').y).toBeGreaterThan(at('A').y);
    expect(at('R').x).toBe((at('A').x + at('B').x) / 2);
    expect(at('C').x).toBe(at('A').x);
    expect(at('B').x).toBeGreaterThan(at('A').x);
  });

  it('places a node with two visible parents once, and nodes no root reaches as roots', () => {
    const g = graph(
      ['R', 'A', 'B', 'C', 'Lone'],
      [
        ['R', 'A', 'HasComponent'],
        ['R', 'B', 'HasComponent'],
        ['A', 'C', 'HasComponent'],
        ['B', 'C', 'HasComponent'],
        ['C', 'R', 'HasComponent'],
      ],
    );
    const positions = layoutAll(g, new Set(['R', 'A', 'B', 'C', 'Lone']), ['R']);
    expect(positions.size).toBe(5);
    expect(positions.get('Lone')!.y).toBe(positions.get('R')!.y);
    expect(positions.get('Lone')!.x).not.toBe(positions.get('R')!.x);
  });

  it('arranges a wide fan in circles around the root', () => {
    const children = Array.from({ length: 20 }, (_, i) => `C${i}`);
    const g = graph(
      ['R', ...children],
      children.map((child) => ['R', child, 'HasComponent']),
    );
    const positions = layoutAll(g, new Set(['R', ...children]), ['R']);
    const root = positions.get('R')!;
    const radii = children.map((child) => Math.round(distance(positions.get(child)!, root)));
    expect(new Set(radii).size).toBe(1);
    expect(radii[0]).toBeGreaterThan(0);
    expect(new Set(children.map((c) => JSON.stringify(positions.get(c)))).size).toBe(20);
  });
});

describe('placeNewNodes', () => {
  const g = graph(
    ['R', 'P', 'A', 'B', 'C', 'Lone', 'Deep'],
    [
      ['R', 'P', 'HasComponent'],
      ['P', 'A', 'HasComponent'],
      ['P', 'B', 'HasComponent'],
      ['P', 'C', 'HasComponent'],
      ['A', 'Deep', 'HasComponent'],
    ],
  );
  const existing = new Map<string, XYPosition>([
    ['R', { x: 0, y: 0 }],
    ['P', { x: 300, y: 0 }],
  ]);

  it('keeps the existing nodes and puts the new children away from the others', () => {
    const visible = new Set(['R', 'P', 'A', 'B', 'C']);
    const positions = placeNewNodes(g, visible, new Set(['A', 'B', 'C']), existing);
    expect(positions.get('R')).toEqual({ x: 0, y: 0 });
    expect(positions.get('P')).toEqual({ x: 300, y: 0 });
    for (const id of ['A', 'B', 'C']) {
      const position = positions.get(id)!;
      expect(distance(position, existing.get('P')!)).toBeGreaterThanOrEqual(150);
      // 既存ノードの重心（R と P の中間）から見て、親の向こう側
      expect(position.x).toBeGreaterThan(300);
    }
    // 真ん中の子は、重心から親へ向かう方向の先
    expect(positions.get('B')!.y).toBeCloseTo(0);
    expect(positions.get('A')!.y).not.toBeCloseTo(positions.get('C')!.y);
  });

  it('places the children of new nodes too', () => {
    const visible = new Set(['R', 'P', 'A', 'Deep']);
    const positions = placeNewNodes(g, visible, new Set(['A', 'Deep']), existing);
    expect(distance(positions.get('Deep')!, positions.get('A')!)).toBeGreaterThanOrEqual(150);
  });

  it('puts a single child below a parent at the centroid', () => {
    const only = new Map<string, XYPosition>([['P', { x: 10, y: 10 }]]);
    const positions = placeNewNodes(g, new Set(['P', 'A']), new Set(['A']), only);
    expect(positions.get('A')!.x).toBeCloseTo(10);
    expect(positions.get('A')!.y).toBeGreaterThan(10);
  });

  it('puts nodes without a placed parent outside the others', () => {
    const visible = new Set(['R', 'P', 'Lone', 'Deep']);
    const positions = placeNewNodes(g, visible, new Set(['Lone', 'Deep']), existing);
    const lone = positions.get('Lone')!;
    const deep = positions.get('Deep')!;
    expect(lone.x).toBeLessThan(0);
    expect(lone.y).toBeGreaterThan(0);
    expect(deep.y).toBeGreaterThan(lone.y);
  });

  it('starts at the origin when nothing is placed yet', () => {
    const positions = placeNewNodes(g, new Set(['Lone']), new Set(['Lone']), new Map());
    expect(positions.get('Lone')).toEqual({ x: -220, y: 120 });
  });
});

describe('nextPositions', () => {
  const g = graph(
    ['R', 'A', 'B'],
    [
      ['R', 'A', 'HasComponent'],
      ['R', 'B', 'HasComponent'],
    ],
  );

  it('lays everything out the first time and when asked to', () => {
    const first = nextPositions(g, new Set(['R']), ['R'], new Map(), false);
    expect(first.mode).toBe('global');
    const moved = new Map([['R', { x: 999, y: 999 }]]);
    const forced = nextPositions(g, new Set(['R']), ['R'], moved, true);
    expect(forced.mode).toBe('global');
    expect(forced.positions.get('R')).not.toEqual({ x: 999, y: 999 });
  });

  it('adds new nodes without moving the others', () => {
    const before = new Map([['R', { x: 5, y: 5 }]]);
    const next = nextPositions(g, new Set(['R', 'A', 'B']), ['R'], before, false);
    expect(next.mode).toBe('incremental');
    expect(next.positions.get('R')).toEqual({ x: 5, y: 5 });
    expect(next.positions.size).toBe(3);
  });

  it('only forgets the hidden nodes when nothing is new', () => {
    const before = new Map([
      ['R', { x: 5, y: 5 }],
      ['A', { x: 9, y: 9 }],
    ]);
    const next = nextPositions(g, new Set(['R']), ['R'], before, false);
    expect(next.mode).toBe('none');
    expect([...next.positions]).toEqual([['R', { x: 5, y: 5 }]]);
  });

  it('lays everything out again when too many nodes are new', () => {
    const children = Array.from({ length: INCREMENTAL_LIMIT + 1 }, (_, i) => `C${i}`);
    const wide = graph(
      ['R', ...children],
      children.map((child) => ['R', child, 'HasComponent']),
    );
    const before = new Map([['R', { x: 5, y: 5 }]]);
    const next = nextPositions(wide, new Set(['R', ...children]), ['R'], before, false);
    expect(next.mode).toBe('global');
  });
});
