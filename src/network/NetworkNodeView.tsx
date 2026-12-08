import { Handle, Position, type NodeProps } from '@xyflow/react';
import { useI18n } from '../i18n/I18nProvider';
import { NODE_CLASS_STYLES, type NetworkFlowNode } from './elements';

/** NodeClass の形と色で描いたノード。隠れている子があれば数を添える */
export function NetworkNodeView({ data }: NodeProps<NetworkFlowNode>) {
  const { t } = useI18n();
  const { shape, color } = NODE_CLASS_STYLES[data.nodeClass];
  const classes = [
    'network-node',
    `network-shape-${shape}`,
    data.own ? 'network-own' : 'network-reference',
    data.dimmed ? 'network-dimmed' : '',
    data.selected ? 'network-selected' : '',
  ];
  return (
    <div className={classes.filter(Boolean).join(' ')} title={data.label.replace('\n', ' ')}>
      <div className="network-node-shape" style={{ backgroundColor: color }} />
      <span className="network-node-label">{data.label}</span>
      {data.hidden > 0 && (
        <span className="network-node-badge" title={t.network.hiddenChildren(data.hidden)}>
          ＋{data.hidden}
        </span>
      )}
      <Handle
        type="source"
        position={Position.Bottom}
        className="network-handle"
        isConnectable={false}
      />
      <Handle
        type="target"
        position={Position.Top}
        className="network-handle"
        isConnectable={false}
      />
    </div>
  );
}
