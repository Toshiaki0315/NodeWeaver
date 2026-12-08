import { useEffect, useMemo, useRef } from 'react';
import {
  Background,
  Controls,
  ReactFlow,
  type Edge,
  type ReactFlowInstance,
  type XYPosition,
} from '@xyflow/react';
import '@xyflow/react/dist/style.css';
import { useI18n } from '../i18n/I18nProvider';
import { flowElements, NODE_HEIGHT, NODE_WIDTH, type NetworkFlowNode } from './elements';
import { NetworkEdgeView } from './NetworkEdgeView';
import { NetworkNodeView } from './NetworkNodeView';
import type { NetworkState } from './state';

const nodeTypes = { network: NetworkNodeView };
const edgeTypes = { network: NetworkEdgeView };
const ANIMATION = { duration: 300 };

interface NetworkViewProps {
  state: NetworkState;
  selectedId: string | null;
  /** 画面の中央に出すノード（count が変わるたびに移動する） */
  focus: { id: string; count: number } | null;
  onNodeClick: (id: string) => void;
  onPaneClick: () => void;
  /** ノードがドラッグで動かされた */
  onMove: (id: string, position: XYPosition) => void;
}

/** 見えているノードと参照のネットワーク図 */
export function NetworkView({
  state,
  selectedId,
  focus,
  onNodeClick,
  onPaneClick,
  onMove,
}: NetworkViewProps) {
  const { t, language } = useI18n();
  const flow = useRef<ReactFlowInstance<NetworkFlowNode, Edge> | null>(null);
  const wrapper = useRef<HTMLDivElement>(null);
  const { graph, visible, positions, layoutCount, placed } = state;
  const { nodes, edges, labelsHidden } = useMemo(
    () => flowElements(graph, visible, positions, { language, selectedId }),
    [graph, visible, positions, language, selectedId],
  );

  const latestPositions = useRef(positions);
  latestPositions.current = positions;
  const seen = useRef<Pick<NetworkViewProps, 'focus'> & { layoutCount: number; placed: string[] }>({
    focus: null,
    layoutCount: -1,
    placed: [],
  });

  // 表示するよう頼まれたノードがあれば中央に出す。なければ、全体を並べ直したときと、
  // 展開で増えたノードが画面の外に置かれたときに、図を画面に収め直す
  useEffect(() => {
    const previous = seen.current;
    seen.current = { focus, layoutCount, placed };
    const instance = flow.current;
    const box = wrapper.current?.getBoundingClientRect();
    if (!instance || !box) return;

    const target = focus !== previous.focus && focus && latestPositions.current.get(focus.id);
    if (target) {
      void instance.setCenter(target.x + NODE_WIDTH / 2, target.y + NODE_HEIGHT / 2, {
        zoom: 1,
        ...ANIMATION,
      });
      return;
    }
    const outside = (id: string) => {
      const { x, y } = latestPositions.current.get(id)!;
      const topLeft = instance.flowToScreenPosition({ x, y });
      const bottomRight = instance.flowToScreenPosition({ x: x + NODE_WIDTH, y: y + NODE_HEIGHT });
      return (
        topLeft.x < box.left ||
        topLeft.y < box.top ||
        bottomRight.x > box.right ||
        bottomRight.y > box.bottom
      );
    };
    if (
      layoutCount !== previous.layoutCount ||
      (placed !== previous.placed && placed.some(outside))
    ) {
      void instance.fitView(ANIMATION);
    }
  }, [focus, layoutCount, placed]);

  return (
    <div ref={wrapper} className="network-view" role="figure" aria-label={t.network.figure}>
      <ReactFlow
        nodes={nodes}
        edges={edges}
        nodeTypes={nodeTypes}
        edgeTypes={edgeTypes}
        fitView
        minZoom={0.05}
        maxZoom={2}
        nodesConnectable={false}
        onlyRenderVisibleElements
        onInit={(instance) => {
          flow.current = instance;
        }}
        onNodeClick={(_, node) => onNodeClick(node.id)}
        onPaneClick={onPaneClick}
        onNodeDrag={(_, node) => onMove(node.id, node.position)}
      >
        <Background />
        <Controls showInteractive={false} position="top-right" />
      </ReactFlow>
      {labelsHidden && <p className="network-note">{t.network.edgeLabelsHidden}</p>}
    </div>
  );
}
