import type { Language } from '../i18n/messages';
import type { NodeClass } from '../types/nodeset';
import type { NetworkNode } from '../types/network';
import dictionary from './translations.json';

/** 標準ノードの日本語名と説明 */
export interface Translation {
  ja: string;
  description?: string;
}

const NODES: Record<string, Translation> = dictionary.nodes;
const REFERENCE_TYPES: Record<string, string> = dictionary.referenceTypes;
const NODE_CLASSES: Record<string, string> = dictionary.nodeClasses;
/** 訳語は OPC UA 標準の名前空間のノードにだけ当てる */
const STANDARD_PREFIX = 'http://opcfoundation.org/UA/::';

export function translationOf(node: NetworkNode): Translation | undefined {
  return node.id.startsWith(STANDARD_PREFIX) ? NODES[node.browseName] : undefined;
}

/** 図に出すノードの名前。日本語表示では標準ノードに日本語名を添える */
export function nodeLabel(node: NetworkNode, language: Language): string {
  const ja = language === 'ja' ? translationOf(node)?.ja : undefined;
  return ja ? `${node.displayName}\n(${ja})` : node.displayName;
}

export function referenceTypeJa(referenceType: string): string | undefined {
  return REFERENCE_TYPES[referenceType];
}

export function nodeClassJa(nodeClass: NodeClass): string | undefined {
  return NODE_CLASSES[nodeClass];
}
