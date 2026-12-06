import type { Reference, ValidationIssue } from '../types/nodeset';

/** UI の表示言語 */
export type Language = 'ja' | 'en';

/** 言語の選択肢（各言語の表記で表示する。先頭が既定） */
export const LANGUAGES: readonly { code: Language; label: string }[] = [
  { code: 'ja', label: '日本語' },
  { code: 'en', label: 'English' },
];

export function isLanguage(value: unknown): value is Language {
  return LANGUAGES.some(({ code }) => code === value);
}

/** 確認ダイアログの文言 */
export interface ConfirmDialog {
  title: string;
  message: string;
  okLabel: string;
  cancelLabel: string;
}

const bulletList = (items: string[]) => items.map((item) => `• ${item}`).join('\n');

/**
 * 英語の文言。OPC UA の属性名（NodeClass, BrowseName など）は仕様上の用語のため、
 * どの言語でも翻訳しない
 */
const en = {
  language: 'Language',
  openNodeSet: 'Open NodeSet…',
  save: 'Save',
  saveAs: 'Save As…',
  undo: 'Undo',
  redo: 'Redo',
  unsavedChanges: 'Unsaved changes',
  ready: 'Ready',
  loading: (fileName: string) => `Loading ${fileName}…`,
  loaded: (count: number, fileName: string) => `Loaded ${count} nodes from ${fileName}`,
  saved: (fileName: string) => `Saved ${fileName}`,
  failedToOpen: (fileName: string, message: string) => `Failed to open ${fileName}: ${message}`,
  emptyState: 'Open a NodeSet2.xml file to get started',
  nodeViews: 'Node views',
  attributesTab: 'Attributes',
  graphTab: 'Graph',
  loadingGraph: 'Loading graph…',
  failedToLoadGraph: (message: string) => `Failed to load graph: ${message}`,
  validationIssues: (count: number) => `Validation issues (${count})`,
  issue: (issue: ValidationIssue) =>
    issue.kind === 'duplicateNodeId'
      ? `NodeId ${issue.nodeId} is defined ${issue.count} times`
      : `${issue.nodeId} has a ${issue.referenceType} reference to missing node ${issue.target}`,
  nodes: 'Nodes',
  noNodes: 'No nodes',
  expand: (label: string) => `Expand ${label}`,
  collapse: (label: string) => `Collapse ${label}`,
  select: (label: string) => `Select ${label}`,
  selectNodePrompt: 'Select a node to see its attributes',
  references: 'References',
  noReferences: 'No references',
  direction: 'Direction',
  target: 'Target',
  forward: 'Forward',
  inverse: 'Inverse',
  editAttributes: 'Edit attributes',
  locale: 'Locale',
  apply: 'Apply',
  addChild: 'Add child',
  childBrowseName: 'Child BrowseName',
  deleteNode: 'Delete node',
  addReference: 'Add reference',
  newNodeSet: 'New…',
  newNodeSetTitle: 'New NodeSet',
  namespaceUri: 'Namespace URI',
  create: 'Create',
  cancel: 'Cancel',
  untitled: 'Untitled',
  created: 'Created a new NodeSet',
  addNode: 'Add node',
  actions: 'Actions',
  removeReference: 'Remove',
  removeReferenceLabel: ({ referenceType, target }: Reference) =>
    `Remove the ${referenceType} reference to ${target}`,
  referenceGraph: 'Reference graph',
  variableAttributes: (nodeClass: string) => `${nodeClass} attributes`,
  valueNotEditable: 'This value is not a scalar of a built-in type, so it cannot be edited here',
  deleteDialog: (label: string): ConfirmDialog => ({
    title: 'Delete node',
    message: `Delete "${label}"? References to this node will also be removed.`,
    okLabel: 'Delete',
    cancelLabel: 'Cancel',
  }),
  discardDialog: (fileName: string): ConfirmDialog => ({
    title: 'Unsaved changes',
    message: `${fileName} has unsaved changes. Discard them and open another file?`,
    okLabel: 'Discard',
    cancelLabel: 'Cancel',
  }),
  quitDialog: (fileName: string): ConfirmDialog => ({
    title: 'Unsaved changes',
    message: `${fileName} has unsaved changes. Quit NodeWeaver and discard them?`,
    okLabel: 'Quit',
    cancelLabel: 'Cancel',
  }),
  dataLossDialog: (items: string[]): ConfirmDialog => ({
    title: 'Content will be lost',
    message: `This file contains content NodeWeaver cannot keep. Saving will remove:\n\n${bulletList(items)}\n\nSave anyway?`,
    okLabel: 'Save',
    cancelLabel: 'Cancel',
  }),
};

export type Messages = typeof en;

const ja: Messages = {
  language: '言語',
  openNodeSet: 'NodeSet を開く…',
  save: '保存',
  saveAs: '別名で保存…',
  undo: '取り消す',
  redo: 'やり直す',
  unsavedChanges: '未保存の変更',
  ready: '準備完了',
  loading: (fileName) => `${fileName} を読み込み中…`,
  loaded: (count, fileName) => `${fileName} から ${count} 個のノードを読み込みました`,
  saved: (fileName) => `${fileName} を保存しました`,
  failedToOpen: (fileName, message) => `${fileName} を開けませんでした: ${message}`,
  emptyState: 'NodeSet2.xml ファイルを開いてください',
  nodeViews: 'ノードの表示',
  attributesTab: '属性',
  graphTab: 'グラフ',
  loadingGraph: 'グラフを読み込み中…',
  failedToLoadGraph: (message) => `グラフを読み込めませんでした: ${message}`,
  validationIssues: (count) => `検証の問題 (${count})`,
  issue: (issue) =>
    issue.kind === 'duplicateNodeId'
      ? `NodeId ${issue.nodeId} が ${issue.count} 回定義されています`
      : `${issue.nodeId} の ${issue.referenceType} 参照先 ${issue.target} が見つかりません`,
  nodes: 'ノード',
  noNodes: 'ノードがありません',
  expand: (label) => `${label} を展開`,
  collapse: (label) => `${label} を折りたたむ`,
  select: (label) => `${label} を選択`,
  selectNodePrompt: 'ノードを選択すると属性が表示されます',
  references: '参照',
  noReferences: '参照はありません',
  direction: '方向',
  target: '参照先',
  forward: '順方向',
  inverse: '逆方向',
  editAttributes: '属性の編集',
  locale: 'ロケール',
  apply: '適用',
  addChild: '子ノードを追加',
  childBrowseName: '子の BrowseName',
  deleteNode: 'ノードを削除',
  addReference: '参照を追加',
  newNodeSet: '新規作成…',
  newNodeSetTitle: '新しい NodeSet',
  namespaceUri: '名前空間 URI',
  create: '作成',
  cancel: 'キャンセル',
  untitled: '無題',
  created: '新しい NodeSet を作成しました',
  addNode: 'ノードを追加',
  actions: '操作',
  removeReference: '削除',
  removeReferenceLabel: ({ referenceType, target }) => `${target} への ${referenceType} 参照を削除`,
  referenceGraph: '参照関係図',
  variableAttributes: (nodeClass) => `${nodeClass} の属性`,
  valueNotEditable: 'この値は組み込み型のスカラーではないため、ここでは編集できません',
  deleteDialog: (label) => ({
    title: 'ノードの削除',
    message: `「${label}」を削除しますか？このノードへの参照も削除されます。`,
    okLabel: '削除',
    cancelLabel: 'キャンセル',
  }),
  discardDialog: (fileName) => ({
    title: '未保存の変更',
    message: `${fileName} には保存されていない変更があります。変更を破棄して別のファイルを開きますか？`,
    okLabel: '破棄',
    cancelLabel: 'キャンセル',
  }),
  quitDialog: (fileName) => ({
    title: '未保存の変更',
    message: `${fileName} には保存されていない変更があります。変更を破棄して NodeWeaver を終了しますか？`,
    okLabel: '終了',
    cancelLabel: 'キャンセル',
  }),
  dataLossDialog: (items) => ({
    title: '失われる内容があります',
    message: `このファイルには NodeWeaver が保持できない内容が含まれています。保存すると次の内容が削除されます:\n\n${bulletList(items)}\n\n保存しますか？`,
    okLabel: '保存',
    cancelLabel: 'キャンセル',
  }),
};

export const messages: Record<Language, Messages> = { ja, en };
