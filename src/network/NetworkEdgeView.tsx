import { BaseEdge, type EdgeProps } from '@xyflow/react';
import { clipToBox } from './elements';

/** ノードの中心どうしを結ぶ直線を、両端のノードの手前で止めて描く */
export function NetworkEdgeView({
  id,
  sourceX,
  sourceY,
  targetX,
  targetY,
  label,
  markerEnd,
  style,
}: EdgeProps) {
  const source = { x: sourceX, y: sourceY };
  const target = { x: targetX, y: targetY };
  const from = clipToBox(target, source);
  const to = clipToBox(source, target);
  return (
    <BaseEdge
      id={id}
      path={`M ${from.x},${from.y} L ${to.x},${to.y}`}
      label={label}
      labelX={(from.x + to.x) / 2}
      labelY={(from.y + to.y) / 2}
      labelStyle={{ fontSize: 10, fill: '#57606a' }}
      labelBgPadding={[4, 2]}
      labelBgBorderRadius={3}
      markerEnd={markerEnd}
      style={style}
    />
  );
}
