import type { NodeClass } from './nodeset';

/** ネットワーク図のノード（Rust 側 `domain::NetworkNode`） */
export interface NetworkNode {
  /** 名前空間 URI で修飾した ID（`<名前空間 URI>::i=1001`） */
  id: string;
  /** 編集中の NodeSet の名前空間番号での NodeId（その名前空間が無ければ無い） */
  nodeId?: string;
  browseName: string;
  displayName: string;
  nodeClass: NodeClass;
  description?: string;
  /** 編集中の NodeSet のノードか（参照用 NodeSet のノードなら false） */
  own: boolean;
}

/** 順方向（source → target）にそろえた参照（Rust 側 `domain::NetworkEdge`） */
export interface NetworkEdge {
  source: string;
  target: string;
  referenceType: string;
  /** 階層参照か（図では親子として折り畳む） */
  hierarchical: boolean;
}

/** 開いている NodeSet と参照用 NodeSet をまとめた図のデータ（Rust 側 `domain::NetworkGraph`） */
export interface NetworkGraph {
  namespaces: string[];
  nodes: NetworkNode[];
  edges: NetworkEdge[];
  /** 最初に表示するノード */
  roots: string[];
  /** 相手のノードが無くて図に出せない参照の数 */
  unresolved: number;
}
