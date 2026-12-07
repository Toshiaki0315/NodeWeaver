import { describe, it, expect } from 'vitest';
import { MarkerType, Position } from '@xyflow/react';
import { COLUMN_GAP, ROW_GAP, layoutReferenceGraph } from '../components/graphLayout';
import { sampleGraph } from './fixtures';
import type { ReferenceGraph } from '../types/nodeset';

function positionOf(layout: ReturnType<typeof layoutReferenceGraph>, id: string) {
  return layout.nodes.find((node) => node.id === id)!.position;
}

describe('layoutReferenceGraph', () => {
  it('places the center at the origin, sources on the left and targets on the right', () => {
    const layout = layoutReferenceGraph(sampleGraph);

    expect(positionOf(layout, 'ns=1;i=1001')).toEqual({ x: 0, y: 0 });
    expect(positionOf(layout, 'i=85')).toEqual({ x: -COLUMN_GAP, y: 0 });
    expect(positionOf(layout, 'i=58')).toEqual({ x: COLUMN_GAP, y: -ROW_GAP / 2 });
    expect(positionOf(layout, 'ns=1;i=1002')).toEqual({ x: COLUMN_GAP, y: ROW_GAP / 2 });
  });

  it('describes nodes with labels, classes and connection sides', () => {
    const { nodes } = layoutReferenceGraph(sampleGraph);

    expect(nodes[0]).toMatchObject({
      id: 'ns=1;i=1001',
      data: { label: 'SampleDevice', nodeClass: 'Object', external: false },
      className: 'graph-node center',
      sourcePosition: Position.Right,
      targetPosition: Position.Left,
    });
    expect(nodes[1]).toMatchObject({
      data: { label: 'Objects', external: true },
      className: 'graph-node external',
    });
    expect(nodes[3].className).toBe('graph-node');
  });

  it('turns references into labelled arrows', () => {
    const { edges } = layoutReferenceGraph(sampleGraph);

    expect(edges).toHaveLength(3);
    expect(edges[0]).toEqual({
      id: 'e0',
      source: 'i=85',
      target: 'ns=1;i=1001',
      label: 'Organizes',
      markerEnd: { type: MarkerType.ArrowClosed },
    });
  });

  it('puts nodes that are both source and target on the right', () => {
    const graph: ReferenceGraph = {
      nodes: [
        { nodeId: 'a', label: 'A', nodeClass: 'Object', isCenter: true },
        { nodeId: 'b', label: 'B', nodeClass: 'Object', isCenter: false },
      ],
      edges: [
        { source: 'b', target: 'a', referenceType: 'Organizes' },
        { source: 'a', target: 'b', referenceType: 'HasNotifier' },
      ],
      omitted: 0,
    };
    expect(positionOf(layoutReferenceGraph(graph), 'b')).toEqual({ x: COLUMN_GAP, y: 0 });
  });

  it('falls back to the first node when no node is marked as center', () => {
    const graph: ReferenceGraph = {
      nodes: [
        { nodeId: 'a', label: 'A', nodeClass: 'Object', isCenter: false },
        { nodeId: 'b', label: 'B', isCenter: false },
      ],
      edges: [{ source: 'a', target: 'b', referenceType: 'HasTypeDefinition' }],
      omitted: 0,
    };
    const layout = layoutReferenceGraph(graph);
    expect(positionOf(layout, 'a')).toEqual({ x: 0, y: 0 });
    expect(layout.nodes[0].className).toBe('graph-node center');
    expect(positionOf(layout, 'b')).toEqual({ x: COLUMN_GAP, y: 0 });
  });
});
