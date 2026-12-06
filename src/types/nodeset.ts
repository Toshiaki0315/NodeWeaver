// Rust 側 `domain::NodeSetOverview` の JSON 表現（src-tauri/src/domain/overview.rs と対応）

export type NodeClass =
  | "Object"
  | "Variable"
  | "Method"
  | "ObjectType"
  | "VariableType"
  | "DataType"
  | "ReferenceType";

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
    | { nodeClass: "Object"; parentNodeId?: string; eventNotifier: number }
    | {
        nodeClass: "Variable";
        parentNodeId?: string;
        dataType: string;
        valueRank: number;
        arrayDimensions?: string;
        accessLevel: number;
        userAccessLevel: number;
        historizing: boolean;
        /** Value 要素の内容（Variant の XML 表現） */
        value?: string;
      }
    | { nodeClass: "Method"; parentNodeId?: string; executable: boolean }
    | { nodeClass: "ObjectType"; isAbstract: boolean }
    | {
        nodeClass: "VariableType";
        dataType: string;
        valueRank: number;
        arrayDimensions?: string;
        isAbstract: boolean;
        value?: string;
      }
    | { nodeClass: "DataType"; isAbstract: boolean }
    | {
        nodeClass: "ReferenceType";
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
  | { kind: "duplicateNodeId"; nodeId: string; count: number }
  | {
      kind: "unresolvedReference";
      nodeId: string;
      referenceType: string;
      target: string;
    }
);

export interface NodeSetOverview {
  namespaceUris: string[];
  nodes: UANode[];
  tree: TreeItem[];
  issues: ValidationIssue[];
  /** `nodes` と同じ並びで、Value が組み込みスカラー型ならその文字列表現 */
  scalarValues: (string | null)[];
  /** `nodes` と同じ並びで、Method ならその引数 */
  methodArguments: (MethodArguments | null)[];
}

/** Rust 側 `domain::Argument`（Method の引数） */
export interface Argument {
  name: string;
  /** NodeSet から読んだものは NodeId 文字列。編集時は Alias・組み込み型名も使える */
  dataType: string;
  valueRank: number;
  /** カンマ区切りの次元の長さ（例: "3,4"） */
  arrayDimensions?: string;
  description?: LocalizedText;
}

export type ArgumentDirection = "input" | "output";

/** Rust 側 `domain::MethodArguments`。プロパティが無ければ空、値を読めなければ null */
export interface MethodArguments {
  input: Argument[] | null;
  output: Argument[] | null;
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

/** Rust 側 `domain::ValueEdit`（Value の変更方法） */
export type ValueEdit =
  { kind: "keep" } | { kind: "clear" } | { kind: "scalar"; text: string };

/** 値と DataType を持つノード */
export type VariableNode = Extract<
  UANode,
  { nodeClass: "Variable" | "VariableType" }
>;

/** Variable / VariableType の属性の更新内容。アクセス属性は Variable のみ */
export interface VariableUpdate {
  dataType: string;
  valueRank: number;
  arrayDimensions?: string;
  accessLevel?: number;
  userAccessLevel?: number;
  historizing?: boolean;
  value: ValueEdit;
}

/** Rust 側 `domain::Edit`（apply_edit コマンドの入力） */
export type Edit =
  | {
      type: "addNode";
      nodeClass: NodeClass;
      browseName: string;
      nodeId?: string;
      parent?: { nodeId: string; referenceType: string };
    }
  | {
      type: "updateNode";
      nodeId: string;
      browseName: string;
      displayName: LocalizedText;
      description?: LocalizedText;
    }
  | { type: "addTopLevelNode"; nodeClass: NodeClass; browseName: string }
  | ({ type: "updateVariable"; nodeId: string } & VariableUpdate)
  | {
      type: "instantiate";
      typeId: string;
      browseName: string;
      parent?: { nodeId: string; referenceType: string };
    }
  | {
      type: "updateMethodArguments";
      nodeId: string;
      direction: ArgumentDirection;
      arguments: Argument[];
    }
  | { type: "deleteNode"; nodeId: string }
  | ({ type: "addReference" | "deleteReference"; nodeId: string } & Reference);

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
