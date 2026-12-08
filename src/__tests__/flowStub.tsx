import { useEffect, type ComponentType, type MouseEvent, type ReactNode } from 'react';
import { vi } from 'vitest';
import type { Edge, Node } from '@xyflow/react';

export const fitViewMock = vi.fn();
export const setCenterMock = vi.fn();
/** 図の座標を画面の座標にする（既定ではそのまま返す） */
export const flowToScreenMock = vi.fn((position: { x: number; y: number }) => position);

interface FlowStubProps {
  nodes: Node[];
  edges: Edge[];
  nodeTypes: Record<string, ComponentType<{ id: string; data: unknown }>>;
  onNodeClick: (event: MouseEvent, node: Node) => void;
  onPaneClick: (event: MouseEvent) => void;
  onNodeDrag: (event: MouseEvent, node: Node, nodes: Node[]) => void;
  onInit: (instance: unknown) => void;
  fitView?: boolean;
  children: ReactNode;
}

/** ノードは登録された部品で描き、クリック・ドラッグ・余白のクリックをボタンで起こせるようにする */
function ReactFlow({
  nodes,
  edges,
  nodeTypes,
  onNodeClick,
  onPaneClick,
  onNodeDrag,
  onInit,
  fitView,
  children,
}: FlowStubProps) {
  useEffect(() => {
    onInit({
      fitView: fitViewMock,
      setCenter: setCenterMock,
      flowToScreenPosition: flowToScreenMock,
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  return (
    <div data-testid="flow" data-fit-view={String(fitView)}>
      <button type="button" onClick={onPaneClick}>
        pane
      </button>
      {nodes.map((node) => {
        const NodeView = nodeTypes[node.type!];
        return (
          <div key={node.id}>
            <div
              data-testid={`node ${node.id}`}
              data-x={node.position.x}
              onClick={(event) => onNodeClick(event, node)}
            >
              <NodeView id={node.id} data={node.data} />
            </div>
            <button
              type="button"
              onClick={(event) => {
                const moved = { ...node, position: { x: 11, y: 22 } };
                onNodeDrag(event, moved, [moved]);
              }}
            >{`drag ${node.id}`}</button>
          </div>
        );
      })}
      {edges.map((edge) => (
        <span key={edge.id} data-testid="edge">
          {`${edge.source} ${String(edge.label)} ${edge.target}`}
        </span>
      ))}
      {children}
    </div>
  );
}

/** jsdom では React Flow の描画（サイズ計測・SVG）が動かないため、受け渡しだけを検証する */
export function flowStub(original: typeof import('@xyflow/react')) {
  return {
    ...original,
    ReactFlow,
    Background: () => <div data-testid="background" />,
    Controls: ({ position }: { position?: string }) => (
      <div data-testid="controls" data-position={position} />
    ),
    Handle: ({ type }: { type: string }) => <i data-testid={`handle-${type}`} />,
    BaseEdge: ({ path, label }: { path: string; label?: ReactNode }) => (
      <svg>
        <path data-testid="edge-path" d={path} />
        <text>{label}</text>
      </svg>
    ),
  };
}
