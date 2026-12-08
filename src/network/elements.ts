import { MarkerType, Position, type Edge, type Node, type XYPosition } from '@xyflow/react';
import type { Language } from '../i18n/messages';
import type { NodeClass } from '../types/nodeset';
import type { NetworkGraph } from '../types/network';
import { hiddenChildrenCounts, neighborsOf } from './hierarchy';
import { nodeLabel } from './translate';

export const NODE_WIDTH = 160;
export const NODE_HEIGHT = 52;
/** 見えている参照がこれより多ければ、参照型の名前を出さない */
export const EDGE_LABEL_LIMIT = 80;
/** 矢印の先とノードの間のすき間 */
const EDGE_GAP = 6;

export type NodeShape = 'ellipse' | 'rounded' | 'diamond' | 'hexagon' | 'octagon' | 'tag';

/** NodeClass ごとの形と色 */
export const NODE_CLASS_STYLES: Record<NodeClass, { shape: NodeShape; color: string }> = {
  Object: { shape: 'ellipse', color: '#3b82f6' },
  Variable: { shape: 'rounded', color: '#10b981' },
  Method: { shape: 'diamond', color: '#f59e0b' },
  ObjectType: { shape: 'hexagon', color: '#8b5cf6' },
  VariableType: { shape: 'hexagon', color: '#14b8a6' },
  ReferenceType: { shape: 'tag', color: '#ef4444' },
  DataType: { shape: 'octagon', color: '#6366f1' },
};

export interface ReferenceStyle {
  color: string;
  width: number;
  dash?: string;
}

/** 参照型ごとの線 */
export const REFERENCE_STYLES: Record<string, ReferenceStyle> = {
  HasComponent: { color: '#2563eb', width: 2 },
  HasProperty: { color: '#059669', width: 2, dash: '6 4' },
  Organizes: { color: '#9ca3af', width: 2 },
  HasTypeDefinition: { color: '#8b5cf6', width: 2, dash: '2 4' },
  HasSubtype: { color: '#7c3aed', width: 3 },
};
export const OTHER_REFERENCE_STYLE: ReferenceStyle = { color: '#94a3b8', width: 1.5 };

export interface NetworkNodeData extends Record<string, unknown> {
  label: string;
  nodeClass: NodeClass;
  /** 編集中の NodeSet のノードか */
  own: boolean;
  /** 隠れている子の数 */
  hidden: number;
  /** 選択中のノードとつながっていないので薄くする */
  dimmed: boolean;
  selected: boolean;
}

export type NetworkFlowNode = Node<NetworkNodeData, 'network'>;

interface ElementOptions {
  language: Language;
  selectedId?: string | null;
}

/** 見えているノードと、その間の参照を React Flow の要素にする */
export function flowElements(
  graph: NetworkGraph,
  visible: ReadonlySet<string>,
  positions: ReadonlyMap<string, XYPosition>,
  { language, selectedId }: ElementOptions,
): { nodes: NetworkFlowNode[]; edges: Edge[]; labelsHidden: boolean } {
  const hidden = hiddenChildrenCounts(graph, visible);
  const near = selectedId && visible.has(selectedId) ? neighborsOf(graph, visible, selectedId) : null;
  const center = { x: NODE_WIDTH / 2, y: NODE_HEIGHT / 2, width: 0, height: 0 };

  const nodes = graph.nodes.flatMap((node): NetworkFlowNode[] => {
    const position = positions.get(node.id);
    if (!visible.has(node.id) || !position) return [];
    return [
      {
        id: node.id,
        type: 'network',
        position,
        width: NODE_WIDTH,
        height: NODE_HEIGHT,
        measured: { width: NODE_WIDTH, height: NODE_HEIGHT },
        handles: [
          { type: 'source', position: Position.Bottom, ...center },
          { type: 'target', position: Position.Top, ...center },
        ],
        data: {
          label: nodeLabel(node, language),
          nodeClass: node.nodeClass,
          own: node.own,
          hidden: hidden.get(node.id) ?? 0,
          dimmed: near !== null && !near.has(node.id),
          selected: node.id === selectedId,
        },
      },
    ];
  });

  const shown = graph.edges.filter(
    (edge) =>
      visible.has(edge.source) &&
      visible.has(edge.target) &&
      positions.has(edge.source) &&
      positions.has(edge.target),
  );
  const labelsHidden = shown.length > EDGE_LABEL_LIMIT;
  const edges = shown.map((edge): Edge => {
    const style = REFERENCE_STYLES[edge.referenceType] ?? OTHER_REFERENCE_STYLE;
    const related = near === null || edge.source === selectedId || edge.target === selectedId;
    return {
      id: `${edge.source}|${edge.referenceType}|${edge.target}`,
      source: edge.source,
      target: edge.target,
      type: 'network',
      label: labelsHidden ? undefined : edge.referenceType,
      markerEnd: { type: MarkerType.ArrowClosed, color: style.color },
      style: {
        stroke: style.color,
        strokeWidth: style.width,
        strokeDasharray: style.dash,
        opacity: related ? 1 : 0.15,
      },
    };
  });
  return { nodes, edges, labelsHidden };
}

/** from から to（ノードの中心）へ向かう線が、to のノードを囲む箱に入る点 */
export function clipToBox(from: XYPosition, to: XYPosition): XYPosition {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const scale = Math.min(
    dx === 0 ? Infinity : (NODE_WIDTH / 2 + EDGE_GAP) / Math.abs(dx),
    dy === 0 ? Infinity : (NODE_HEIGHT / 2 + EDGE_GAP) / Math.abs(dy),
  );
  if (scale >= 1) return to;
  return { x: to.x - dx * scale, y: to.y - dy * scale };
}
