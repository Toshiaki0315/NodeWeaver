import { MarkerType, Position, type Edge, type Node, type XYPosition } from '@xyflow/react';
import type { GraphNode, NodeClass, ReferenceGraph } from '../types/nodeset';

/** 中心ノードと左右の列の水平間隔 */
export const COLUMN_GAP = 300;
/** 同じ列内のノードの垂直間隔 */
export const ROW_GAP = 80;

export interface GraphNodeData extends Record<string, unknown> {
  label: string;
  nodeClass?: NodeClass;
  /** NodeSet 外のノード（選択できない） */
  external: boolean;
}

export interface GraphLayout {
  nodes: Node<GraphNodeData>[];
  edges: Edge[];
}

/**
 * 中心ノードを原点に置き、中心から参照される（中心 → X）ノードを右列、
 * 中心を参照するだけのノードを左列に、それぞれ縦中央揃えで並べる。
 */
export function layoutReferenceGraph(graph: ReferenceGraph): GraphLayout {
  const center = graph.nodes.find((node) => node.isCenter) ?? graph.nodes[0];
  const targets = new Set(
    graph.edges.filter((edge) => edge.source === center.nodeId).map((edge) => edge.target),
  );
  const others = graph.nodes.filter((node) => node !== center);

  const positions = new Map<string, XYPosition>([[center.nodeId, { x: 0, y: 0 }]]);
  const placeColumn = (column: GraphNode[], x: number) => {
    column.forEach((node, i) => {
      positions.set(node.nodeId, { x, y: (i - (column.length - 1) / 2) * ROW_GAP });
    });
  };
  placeColumn(
    others.filter((node) => !targets.has(node.nodeId)),
    -COLUMN_GAP,
  );
  placeColumn(
    others.filter((node) => targets.has(node.nodeId)),
    COLUMN_GAP,
  );

  const nodes = graph.nodes.map((node): Node<GraphNodeData> => {
    const external = node.nodeClass === undefined;
    return {
      id: node.nodeId,
      position: positions.get(node.nodeId)!,
      data: { label: node.label, external, ...(node.nodeClass && { nodeClass: node.nodeClass }) },
      className: ['graph-node', node === center && 'center', external && 'external']
        .filter(Boolean)
        .join(' '),
      sourcePosition: Position.Right,
      targetPosition: Position.Left,
    };
  });

  const edges = graph.edges.map(
    (edge, i): Edge => ({
      id: `e${i}`,
      source: edge.source,
      target: edge.target,
      label: edge.referenceType,
      markerEnd: { type: MarkerType.ArrowClosed },
    }),
  );

  return { nodes, edges };
}
