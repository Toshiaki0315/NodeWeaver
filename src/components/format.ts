import type { LocalizedText, UANode } from '../types/nodeset';

/** ツリーや見出しに表示するノード名（DisplayName が空なら BrowseName） */
export function nodeLabel(node: UANode): string {
  return node.displayName.text || node.browseName;
}

export function formatLocalizedText(text: LocalizedText): string {
  return text.locale ? `${text.text} [${text.locale}]` : text.text;
}

/** BrowseName の名前空間プレフィックス（例: "1:Pump" → "1:"、"Objects" → ""） */
export function namespacePrefix(browseName: string): string {
  const match = /^(\d+):/.exec(browseName);
  return match ? `${match[1]}:` : '';
}

/** QualifiedName として名前部分を持つか（"1:" や空白のみは不可） */
export function hasQualifiedName(value: string): boolean {
  return !/^(\d+:)?\s*$/.test(value);
}
