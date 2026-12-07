import type { ReactNode } from 'react';
import type { UANode } from '../types/nodeset';
import { nodeLabel } from './format';

/** 候補として一度に出すノードの最大数（大きな NodeSet でも入力欄が重くならないように） */
export const MAX_NODE_OPTIONS = 100;

interface NodeOptionsProps {
  id: string;
  candidates: UANode[];
  /** 入力欄の今の文字列。名前か NodeId にこれを含むノードだけを候補にする */
  query: string;
  /** 常に先頭に出す候補 */
  children?: ReactNode;
}

/** NodeId の入力欄の候補（datalist）。入力した文字列に合うノードを先頭から最大 100 件出す */
export function NodeOptions({ id, candidates, query, children }: NodeOptionsProps) {
  return (
    <datalist id={id}>
      {children}
      {matchingNodes(candidates, query).map((candidate, i) => (
        <option
          key={`${i}:${candidate.nodeId}`}
          value={candidate.nodeId}
          label={nodeLabel(candidate)}
        />
      ))}
    </datalist>
  );
}

/** 名前か NodeId に `query` を含む（大文字小文字を区別しない）ノードを、先頭から最大 100 件 */
function matchingNodes(candidates: UANode[], query: string): UANode[] {
  const needle = query.trim().toLowerCase();
  const matches: UANode[] = [];
  for (const candidate of candidates) {
    if (matches.length === MAX_NODE_OPTIONS) {
      break;
    }
    if (
      candidate.nodeId.toLowerCase().includes(needle) ||
      nodeLabel(candidate).toLowerCase().includes(needle)
    ) {
      matches.push(candidate);
    }
  }
  return matches;
}
