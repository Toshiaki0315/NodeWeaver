// Rust 側 `domain::NodeSetOverview` の JSON 表現（src-tauri/src/domain/overview.rs と対応）

export type NodeClass =
  | 'Object'
  | 'Variable'
  | 'Method'
  | 'ObjectType'
  | 'VariableType'
  | 'DataType'
  | 'ReferenceType';

export interface LocalizedText {
  locale?: string;
  text: string;
}

export interface Reference {
  referenceType: string;
  isForward: boolean;
  /** NodeId 文字列（例: "ns=1;i=1001"） */
  target: string;
}

interface NodeBase {
  nodeId: string;
  /** QualifiedName 文字列（例: "1:SampleDevice"） */
  browseName: string;
  displayName: LocalizedText;
  description?: LocalizedText;
  references: Reference[];
}

export type UANode = NodeBase &
  (
    | { nodeClass: 'Object'; parentNodeId?: string; eventNotifier: number }
    | {
        nodeClass: 'Variable';
        parentNodeId?: string;
        dataType: string;
        valueRank: number;
        arrayDimensions?: string;
        accessLevel: number;
      }
    | { nodeClass: 'Method'; parentNodeId?: string; executable: boolean }
    | { nodeClass: 'ObjectType'; isAbstract: boolean }
    | {
        nodeClass: 'VariableType';
        dataType: string;
        valueRank: number;
        arrayDimensions?: string;
        isAbstract: boolean;
      }
    | { nodeClass: 'DataType'; isAbstract: boolean }
    | {
        nodeClass: 'ReferenceType';
        isAbstract: boolean;
        symmetric: boolean;
        inverseName?: LocalizedText;
      }
  );

/** `index` は `NodeSetOverview.nodes` 内の位置 */
export interface TreeItem {
  index: number;
  children: TreeItem[];
}

export type ValidationIssue = { message: string } & (
  | { kind: 'duplicateNodeId'; nodeId: string; count: number }
  | { kind: 'unresolvedReference'; nodeId: string; referenceType: string; target: string }
);

export interface NodeSetOverview {
  namespaceUris: string[];
  nodes: UANode[];
  tree: TreeItem[];
  issues: ValidationIssue[];
}

/** Rust 側 `domain::EditorView` */
export interface EditorView {
  overview: NodeSetOverview;
  canUndo: boolean;
  canRedo: boolean;
  /** 最後の保存（読み込み）以降に変更があるか */
  dirty: boolean;
  /** 読み込み時に取り込めず、保存すると失われる内容 */
  droppedContent: string[];
  /** 直前の編集で追加・更新されたノード */
  focusNodeId?: string;
}

/** Rust 側 `domain::Edit`（apply_edit コマンドの入力） */
export type Edit =
  | {
      type: 'addNode';
      nodeClass: NodeClass;
      browseName: string;
      nodeId?: string;
      parent?: { nodeId: string; referenceType: string };
    }
  | {
      type: 'updateNode';
      nodeId: string;
      browseName: string;
      displayName: LocalizedText;
      description?: LocalizedText;
    }
  | { type: 'addTopLevelNode'; nodeClass: NodeClass; browseName: string }
  | { type: 'deleteNode'; nodeId: string }
  | ({ type: 'addReference' | 'deleteReference'; nodeId: string } & Reference);

/** Rust 側 `domain::ReferenceGraph`（選択ノードを中心とした参照関係） */
export interface GraphNode {
  nodeId: string;
  label: string;
  /** NodeSet 外のノードでは省略 */
  nodeClass?: NodeClass;
  isCenter: boolean;
}

export interface GraphEdge {
  source: string;
  target: string;
  referenceType: string;
}

export interface ReferenceGraph {
  nodes: GraphNode[];
  edges: GraphEdge[];
}
