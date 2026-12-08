import type { LocalizedText, UANode, ValueView } from '../types/nodeset';
import { typedValueText } from './typedValue';

/** ツリーや見出しに表示するノード名（DisplayName が空なら BrowseName） */
export function nodeLabel(node: UANode): string {
  return node.displayName.text || node.browseName;
}

/** NodeId からノード名を引く表（同じ NodeId が複数あれば最初のノードの名前） */
export function nodeLabels(nodes: UANode[]): ReadonlyMap<string, string> {
  const labels = new Map<string, string>();
  for (const node of nodes) {
    if (!labels.has(node.nodeId)) {
      labels.set(node.nodeId, nodeLabel(node));
    }
  }
  return labels;
}

/** NodeId の表示。名前が分かるノードなら名前を添える（例: "DeviceType (ns=2;i=1002)"） */
export function nodeIdLabel(nodeId: string, labels: ReadonlyMap<string, string>): string {
  const label = labels.get(nodeId);
  return label === undefined ? nodeId : `${label} (${nodeId})`;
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

/** ValueRank の名前付きの値（OPC UA Part 3） */
export const VALUE_RANKS: [number, string][] = [
  [-3, 'ScalarOrOneDimension'],
  [-2, 'Any'],
  [-1, 'Scalar'],
  [0, 'OneOrMoreDimensions'],
  [1, 'OneDimension'],
  [2, 'TwoDimensions'],
  [3, 'ThreeDimensions'],
];

/** ValueRank の表示（例: "Scalar (-1)"。名前のない値は数値のみ） */
export function valueRankLabel(valueRank: number): string {
  const name = VALUE_RANKS.find(([rank]) => rank === valueRank)?.[1];
  return name ? `${name} (${valueRank})` : String(valueRank);
}

/** AccessLevel のビットのうち編集画面で扱うもの */
export const ACCESS_LEVEL_BITS: [number, string][] = [
  [1, 'CurrentRead'],
  [2, 'CurrentWrite'],
  [4, 'HistoryRead'],
  [8, 'HistoryWrite'],
];

/** EventNotifier のビット（OPC UA Part 3） */
export const EVENT_NOTIFIER_BITS: [number, string][] = [
  [1, 'SubscribeToEvents'],
  [4, 'HistoryRead'],
  [8, 'HistoryWrite'],
];

/** EventNotifier の表示（例: "1 (SubscribeToEvents)"） */
export function eventNotifierLabel(eventNotifier: number): string {
  const names = EVENT_NOTIFIER_BITS.filter(([bit]) => eventNotifier & bit).map(([, name]) => name);
  return names.length ? `${eventNotifier} (${names.join(', ')})` : String(eventNotifier);
}

/** AccessLevel の表示（例: "3 (CurrentRead, CurrentWrite)"） */
export function accessLevelLabel(accessLevel: number): string {
  const names = ACCESS_LEVEL_BITS.filter(([bit]) => accessLevel & bit).map(([, name]) => name);
  return names.length ? `${accessLevel} (${names.join(', ')})` : String(accessLevel);
}

/** 値を編集できる組み込みスカラー型（Rust 側 `xml::variant::SCALAR_TYPES` と同じ） */
export const BUILT_IN_SCALAR_TYPES = [
  'Boolean',
  'SByte',
  'Byte',
  'Int16',
  'UInt16',
  'Int32',
  'UInt32',
  'Int64',
  'UInt64',
  'Float',
  'Double',
  'String',
  'DateTime',
];

/** 組み込みスカラー型の NodeId（例: "i=11"）なら型名、それ以外はそのまま */
export function builtInTypeName(dataType: string): string {
  const match = /^i=(\d+)$/.exec(dataType.trim());
  return (match && BUILT_IN_SCALAR_TYPES[Number(match[1]) - 1]) || dataType;
}

/** 値の短い表記（スカラーは値、配列は `[1, 2]`、Structure は `X=1, Y=[2]`）。値が無ければ null */
export function valueText(view: ValueView | null | undefined): string | null {
  if (view?.kind === 'scalar') {
    return view.text;
  }
  return view?.value ? typedValueText(view.layout, view.value) : null;
}
