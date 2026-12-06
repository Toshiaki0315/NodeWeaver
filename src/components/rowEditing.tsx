import type { UANode } from '../types/nodeset';
import { BUILT_IN_SCALAR_TYPES, VALUE_RANKS, nodeLabel } from './format';

/** 行を 1 つ上・下へ動かした配列 */
export function moveItem<T>(items: T[], index: number, offset: number): T[] {
  const next = [...items];
  [next[index], next[index + offset]] = [next[index + offset], next[index]];
  return next;
}

/** ValueRank の選択肢。名前のない値も選べるように加える */
export function valueRankOptions(valueRank: number): [number, string][] {
  return VALUE_RANKS.some(([rank]) => rank === valueRank)
    ? VALUE_RANKS
    : [...VALUE_RANKS, [valueRank, String(valueRank)]];
}

export function ValueRankOptions({ valueRank }: { valueRank: number }) {
  return (
    <>
      {valueRankOptions(valueRank).map(([rank, name]) => (
        <option key={rank} value={rank}>
          {name === String(rank) ? name : `${name} (${rank})`}
        </option>
      ))}
    </>
  );
}

/** DataType の入力候補（組み込み型と NodeSet の DataType） */
export function DataTypeOptions({ id, dataTypes }: { id: string; dataTypes: UANode[] }) {
  return (
    <datalist id={id}>
      {BUILT_IN_SCALAR_TYPES.map((type) => (
        <option key={type} value={type} />
      ))}
      {dataTypes.map((type, i) => (
        <option key={`${i}:${type.nodeId}`} value={type.nodeId} label={nodeLabel(type)} />
      ))}
    </datalist>
  );
}

interface RowActionsProps {
  index: number;
  count: number;
  labels: { up: string; down: string; remove: string };
  onMove: (offset: number) => void;
  onRemove: () => void;
}

/** 表の行の「上へ」「下へ」「削除」ボタン */
export function RowActions({ index, count, labels, onMove, onRemove }: RowActionsProps) {
  return (
    <td className="row-actions">
      <button
        type="button"
        aria-label={labels.up}
        disabled={index === 0}
        onClick={() => onMove(-1)}
      >
        ↑
      </button>
      <button
        type="button"
        aria-label={labels.down}
        disabled={index === count - 1}
        onClick={() => onMove(1)}
      >
        ↓
      </button>
      <button type="button" aria-label={labels.remove} onClick={onRemove}>
        ×
      </button>
    </td>
  );
}
