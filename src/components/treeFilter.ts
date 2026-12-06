import type { TreeItem, UANode } from '../types/nodeset';

export interface FilteredTree {
  /** 一致したノードとその祖先だけのツリー（検索語が空なら元のツリー） */
  tree: TreeItem[];
  /** 一致したノードの index（ツリーの表示順） */
  matches: number[];
}

function normalize(query: string): string {
  return query.trim().toLowerCase();
}

function nodeMatches(node: UANode, needle: string): boolean {
  return [node.displayName.text, node.browseName, node.nodeId].some((text) =>
    text.toLowerCase().includes(needle),
  );
}

/** DisplayName・BrowseName・NodeId に検索語を含む（大文字小文字を区別しない）ノードとその祖先に絞る */
export function filterTree(nodes: UANode[], tree: TreeItem[], query: string): FilteredTree {
  const needle = normalize(query);
  if (needle === '') {
    return { tree, matches: [] };
  }
  const matches: number[] = [];
  const keep = (items: TreeItem[]): TreeItem[] =>
    items.flatMap((item) => {
      const matched = nodeMatches(nodes[item.index], needle);
      if (matched) {
        matches.push(item.index);
      }
      const children = keep(item.children);
      return matched || children.length > 0 ? [{ index: item.index, children }] : [];
    });
  return { tree: keep(tree), matches };
}

/** 表示名の中で検索語が現れる範囲 [開始, 終了)。現れなければ null */
export function matchRange(label: string, query: string): [number, number] | null {
  const needle = normalize(query);
  const start = needle === '' ? -1 : label.toLowerCase().indexOf(needle);
  return start < 0 ? null : [start, start + needle.length];
}

/** ツリーに含まれるすべての index（検索結果を展開して表示するのに使う） */
export function allIndexes(tree: TreeItem[]): number[] {
  return tree.flatMap((item) => [item.index, ...allIndexes(item.children)]);
}
