import { useMemo } from 'react';
import { Background, Controls, ReactFlow } from '@xyflow/react';
import '@xyflow/react/dist/style.css';
import type { ReferenceGraph } from '../types/nodeset';
import { layoutReferenceGraph } from './graphLayout';
import { useI18n } from '../i18n/I18nProvider';

interface ReferenceGraphViewProps {
  graph: ReferenceGraph;
  /** NodeSet 内のノードがクリックされたとき（外部ノードは対象外） */
  onSelectNode: (nodeId: string) => void;
}

/** 選択ノードを中心とした参照関係図 */
export function ReferenceGraphView({ graph, onSelectNode }: ReferenceGraphViewProps) {
  const { t } = useI18n();
  const { nodes, edges } = useMemo(() => layoutReferenceGraph(graph), [graph]);

  return (
    <div className="graph-view" role="figure" aria-label={t.referenceGraph}>
      <ReactFlow
        nodes={nodes}
        edges={edges}
        fitView
        nodesDraggable={false}
        nodesConnectable={false}
        onNodeClick={(_, node) => {
          if (!node.data.external) {
            onSelectNode(node.id);
          }
        }}
      >
        <Background />
        <Controls showInteractive={false} />
      </ReactFlow>
      {graph.omitted > 0 && <p className="graph-omitted">{t.graphOmitted(graph.omitted)}</p>}
    </div>
  );
}
