// 開いているファイルの隣に置く、書き出し先などのパス

import type { ExportFormat } from './types/nodeset';

/** パスのファイル名（macOS・Windows の区切りのどちらでもよい） */
export function baseName(path: string): string {
  return path.slice(Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1);
}

/** `path` の拡張子を `extension` に替えたパス */
export function withExtension(path: string, extension: string): string {
  const name = baseName(path);
  const dot = name.lastIndexOf('.');
  const stem = dot > 0 ? name.slice(0, dot) : name;
  return `${path.slice(0, path.length - name.length)}${stem}.${extension}`;
}

/** 開いているファイルの隣に、拡張子を書き出す形式のものに替えて置くパス（未保存なら nodes） */
export function exportPathFor(path: string | null, format: ExportFormat): string {
  // NodeSet2.xml は開いているファイルを上書きしないよう、別の名前にする
  const extension = {
    csv: 'csv',
    markdown: 'md',
    nodeSet: 'subset.xml',
    xmlSchema: 'xsd',
    jsonSchema: 'schema.json',
    modelDesign: 'ModelDesign.xml',
    binarySchema: 'Types.bsd',
  }[format];
  return path === null ? `nodes.${extension}` : withExtension(path, extension);
}

/** 開いているファイルの隣に置く NodeId 一覧 CSV のパス（未保存なら NodeIds.csv） */
export function nodeIdCsvPathFor(path: string | null): string {
  return path === null ? 'NodeIds.csv' : withExtension(path, 'NodeIds.csv');
}
