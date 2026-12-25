// Rust 側 `domain::NodeSetOverview` の JSON 表現（src-tauri/src/domain/overview.rs と対応）

import type { CommandError } from './errors';

export type NodeClass =
  'Object' | 'Variable' | 'Method' | 'ObjectType' | 'VariableType' | 'DataType' | 'ReferenceType';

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

/** ノードの公開状態（Rust 側 `domain::ReleaseStatus`） */
export type ReleaseStatus = 'Released' | 'Draft' | 'Deprecated';

interface NodeBase {
  nodeId: string;
  /** QualifiedName 文字列（例: "1:SampleDevice"） */
  browseName: string;
  displayName: LocalizedText;
  description?: LocalizedText;
  references: Reference[];
  /** 公開状態（Released なら無い） */
  releaseStatus?: ReleaseStatus;
  /** コード生成用の名前 */
  symbolicName?: string;
  categories?: string[];
  /** 仕様書へのリンクなど */
  documentation?: string;
  /** 2 つ目以降のロケールの DisplayName・Description（翻訳） */
  additionalDisplayNames?: LocalizedText[];
  additionalDescriptions?: LocalizedText[];
  /** 書き込める属性のビット（0 なら無い） */
  writeMask?: number;
  userWriteMask?: number;
  /** 通信の制約のビット（無ければ名前空間の既定に従う） */
  accessRestrictions?: number;
  rolePermissions?: RolePermission[];
}

/** Rust 側 `domain::StateMachineView`（ステートマシンの型の State と Transition） */
export interface StateMachineView {
  states: { nodeId: string; browseName: string; number?: number; initial: boolean }[];
  transitions: {
    nodeId: string;
    browseName: string;
    number?: number;
    /** 遷移元・遷移先の State の NodeId */
    from?: string;
    to?: string;
  }[];
}

/** Rust 側 `domain::DesignNotes`（設計書だけに書く項目。空のものは持たない） */
export interface DesignNotes {
  /** 担当（値を書き込む装置・部署など） */
  owner?: string;
  updateCycle?: string;
  /** 保持性（電源を切っても値を保つか） */
  retention?: string;
  errorCondition?: string;
  verification?: string;
  remarks?: string;
}

/** Rust 側 `domain::AccessAttributes`（アクセスに関する属性の変更） */
export interface AccessAttributes {
  writeMask: number;
  userWriteMask: number;
  accessRestrictions?: number;
  rolePermissions: RolePermission[];
  /** ミリ秒。Variable だけが持つ */
  minimumSamplingInterval?: string;
}

/** Rust 側 `domain::NodeMetadata`（補助的な属性と翻訳の変更） */
export interface NodeMetadata {
  symbolicName?: string;
  releaseStatus: ReleaseStatus;
  categories: string[];
  documentation?: string;
  displayNames: LocalizedText[];
  descriptions: LocalizedText[];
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
        userAccessLevel: number;
        historizing: boolean;
        /** ミリ秒（無ければ未指定） */
        minimumSamplingInterval?: string;
        /** Value 要素の内容（Variant の XML 表現） */
        value?: string;
      }
    | { nodeClass: 'Method'; parentNodeId?: string; executable: boolean }
    | { nodeClass: 'ObjectType'; isAbstract: boolean }
    | {
        nodeClass: 'VariableType';
        dataType: string;
        valueRank: number;
        arrayDimensions?: string;
        isAbstract: boolean;
        value?: string;
      }
    | { nodeClass: 'DataType'; isAbstract: boolean; definition?: DataTypeDefinition }
    | {
        nodeClass: 'ReferenceType';
        isAbstract: boolean;
        symmetric: boolean;
        inverseName?: LocalizedText;
      }
  );

/** Rust 側 `domain::XmlExtras`（NodeWeaver が扱わず、XML のまま保持する属性・子要素） */
export interface XmlExtras {
  attributes?: [string, string][];
  elements?: string[];
}

/** Rust 側 `domain::RolePermission`（ロールごとの権限） */
export interface RolePermission {
  roleId: string;
  permissions: number;
}

/** Rust 側 `domain::ModelTableEntry`（`Model` 要素、またはその `RequiredModel`） */
export interface ModelTableEntry {
  modelUri: string;
  xmlSchemaUri?: string;
  version?: string;
  /** xs:dateTime の表記のまま */
  publicationDate?: string;
  modelVersion?: string;
  rolePermissions?: RolePermission[];
  requiredModels?: ModelTableEntry[];
  extras?: XmlExtras;
}

/** Rust 側 `domain::DataTypeField`（構造体のフィールド、または列挙型・OptionSet の値） */
export interface DataTypeField {
  name: string;
  symbolicName?: string;
  dataType: string;
  valueRank: number;
  arrayDimensions?: string;
  maxStringLength: number;
  /** 列挙値・OptionSet のビット位置 */
  value?: number;
  isOptional: boolean;
  allowSubTypes: boolean;
  displayNames?: LocalizedText[];
  descriptions?: LocalizedText[];
  extras?: XmlExtras;
}

/** Rust 側 `domain::DataTypeDefinition`（`Definition` 要素） */
export interface DataTypeDefinition {
  name: string;
  symbolicName?: string;
  isUnion: boolean;
  isOptionSet: boolean;
  fields: DataTypeField[];
  extras?: XmlExtras;
}

/** Rust 側 `domain::DefinitionKind`（定義を持てる DataType の種類） */
export type DefinitionKind = 'structure' | 'union' | 'enumeration' | 'optionSet';

/** `index` は `NodeSetOverview.nodes` 内の位置 */
export interface TreeItem {
  index: number;
  children: TreeItem[];
}

/** UA Cloud Library の 1 回の検索で受け取る件数（Rust 側 `domain::cloud_library::PAGE_SIZE`） */
export const CLOUD_PAGE_SIZE = 50;

/** UA Cloud Library で見つかった NodeSet（Rust 側 `domain::cloud_library::CloudNodeSet`） */
export interface CloudNodeSet {
  /** ダウンロードに使う番号 */
  identifier: number;
  title: string;
  namespaceUri: string;
  version?: string;
  /** 公開日（YYYY-MM-DD） */
  publicationDate?: string;
  description?: string;
}

/** 検証の項目（Rust 側 `domain::ValidationRule`。設定画面に並べる順） */
export const VALIDATION_RULES = [
  'duplicateNodeId',
  'unresolvedReference',
  'missingTypeDefinition',
  'invalidTypeDefinition',
  'unknownDataType',
  'missingMandatoryChild',
  'duplicateBrowseName',
  'declarationMismatch',
  'valueTypeMismatch',
  'invalidRange',
  'missingModellingRule',
] as const;
export type ValidationRule = (typeof VALIDATION_RULES)[number];

/** 問題の重要度（Rust 側 `domain::Severity`） */
export type Severity = 'error' | 'warning';

/** 検証の 1 項目の設定（Rust 側 `domain::RuleSetting`） */
export interface RuleSetting {
  rule: ValidationRule;
  enabled: boolean;
  severity: Severity;
}

/** 検証の設定（Rust 側 `domain::ValidationOptions`） */
export interface ValidationOptions {
  rules: RuleSetting[];
}

export type ValidationIssue = { message: string; severity: Severity } & (
  | { kind: 'duplicateNodeId'; nodeId: string; count: number }
  | {
      kind: 'unresolvedReference';
      nodeId: string;
      referenceType: string;
      target: string;
    }
  | { kind: 'missingTypeDefinition'; nodeId: string }
  | { kind: 'invalidTypeDefinition'; nodeId: string; typeDefinition: string }
  | { kind: 'unknownDataType'; nodeId: string; dataType: string; field?: string }
  | {
      kind: 'missingMandatoryChild';
      nodeId: string;
      typeDefinition: string;
      browseName: string;
    }
  | { kind: 'duplicateBrowseName'; nodeId: string; browseName: string; count: number }
  | {
      kind: 'declarationMismatch';
      nodeId: string;
      declaration: string;
      /** 合わない属性（DataType・ValueRank） */
      attribute: string;
      expected: string;
      actual: string;
    }
  | { kind: 'valueTypeMismatch'; nodeId: string; dataType: string; valueType: string }
  | { kind: 'invalidRange'; nodeId: string; low: string; high: string }
  | { kind: 'missingModellingRule'; nodeId: string; parent: string }
);

export interface NodeSetOverview {
  namespaceUris: string[];
  models: ModelTableEntry[];
  nodes: UANode[];
  tree: TreeItem[];
  issues: ValidationIssue[];
  /** `nodes` と同じ並びで、Variable / VariableType の値を表示・編集できる形 */
  values: (ValueView | null)[];
  /** `nodes` と同じ並びで、Method ならその引数 */
  methodArguments: (MethodArguments | null)[];
  /** `nodes` と同じ並びで、定義を持てる DataType ならその種類 */
  definitionKinds: (DefinitionKind | null)[];
  /** `nodes` と同じ並びで、インスタンス宣言（型の下の Object・Variable・Method）ならその ModellingRule */
  instanceDeclarations: (InstanceDeclaration | null)[];
  /** `nodes` と同じ並びで、アナログ値の Variable・VariableType ならその EngineeringUnits・EURange・InstrumentRange */
  analogItems: (AnalogView | null)[];
  /** `nodes` と同じ並びで、設計書だけに書く項目（記録が無ければ null） */
  designNotes: (DesignNotes | null)[];
  /** `nodes` と同じ並びで、ステートマシンの型ならその State と Transition */
  stateMachines: (StateMachineView | null)[];
}

/** Rust 側 `domain::EuInformation`（EngineeringUnits の値） */
export interface EuInformation {
  namespaceUri: string;
  unitId: number;
  displayName: LocalizedText;
  description: LocalizedText;
}

/** Rust 側 `domain::Range`（EURange・InstrumentRange の値） */
export interface Range {
  low: number;
  high: number;
}

/** Rust 側 `domain::analog::AnalogProperty` */
export type AnalogProperty = 'engineeringUnits' | 'euRange' | 'instrumentRange';

/** アナログ値のプロパティの値。プロパティが無い（読めない）ものは省略 */
interface AnalogValues {
  engineeringUnits?: EuInformation;
  euRange?: Range;
  instrumentRange?: Range;
}

/** Rust 側 `domain::analog::AnalogView` */
export interface AnalogView extends AnalogValues {
  /** ノードはあるが、値が無いか読めないプロパティ */
  unreadable?: AnalogProperty[];
}

/** アナログ値のプロパティの変更。省略したものは、`keep` に無ければ削除する */
export interface AnalogUpdate extends AnalogValues {
  /** 値を省略しても削除せず、今のまま残すプロパティ */
  keep?: AnalogProperty[];
}

/** Rust 側 `domain::type_attributes::ModellingRule`（インスタンス宣言の標準の ModellingRule） */
export type ModellingRule =
  | 'Mandatory'
  | 'Optional'
  | 'MandatoryPlaceholder'
  | 'OptionalPlaceholder';

/** Rust 側 `domain::InheritedMember`（上位の型・Interface から継承した子ノード） */
export interface InheritedMember {
  browseName: string;
  displayName: string;
  nodeClass: NodeClass;
  referenceType: string;
  modellingRule?: ModellingRule;
  /** 子ノードを宣言している型・Interface */
  declaredBy: string;
  declaredByLabel: string;
  /** 子ノードが編集中の NodeSet にあれば、その NodeId */
  nodeId?: string;
}

/** Rust 側 `domain::AvailableMember`（インスタンスに追加できる、型のインスタンス宣言） */
export interface AvailableMember {
  browseName: string;
  displayName: string;
  nodeClass: NodeClass;
  modellingRule: ModellingRule;
  /** 宣言を持つ型（または型の中の宣言）の名前 */
  declaredByLabel: string;
}

/** Rust 側 `domain::MemberChoice`（追加する宣言と、作る子の BrowseName） */
export interface MemberChoice {
  declaration: string;
  /** Placeholder では必須。それ以外は省略すると宣言と同じ */
  browseName?: string;
}

/** Rust 側 `domain::TypeTreeItem`（型の継承関係の木の 1 項目） */
export interface TypeTreeItem {
  nodeId: string;
  label: string;
  /** 見つからない上位の型なら省略 */
  nodeClass?: NodeClass;
  /** 編集中の NodeSet が定義する型か */
  local: boolean;
  isAbstract: boolean;
  children: TypeTreeItem[];
}

/** Rust 側 `domain::TypeDetails`（型の内容。参照用 NodeSet の型も閲覧できる） */
export interface TypeDetails {
  nodeId: string;
  label: string;
  browseName: string;
  nodeClass: NodeClass;
  /** 編集中の NodeSet が定義する型か */
  local: boolean;
  isAbstract: boolean;
  description?: string;
  /** 直接の上位の型 */
  supertype?: string;
  /** 型自身の子と、継承した子（近い型から順） */
  members: InheritedMember[];
}

/** Rust 側 `domain::type_attributes::InstanceDeclaration` */
export interface InstanceDeclaration {
  modellingRule?: ModellingRule;
}

/** 型の属性の変更（Symmetric・InverseName は ReferenceType だけが持つ） */
export interface TypeAttributesUpdate {
  isAbstract: boolean;
  symmetric?: boolean;
  inverseName?: LocalizedText;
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

export type ArgumentDirection = 'input' | 'output';

/** Rust 側 `domain::MethodArguments`。プロパティが無ければ空、値を読めなければ null */
export interface MethodArguments {
  input: Argument[] | null;
  output: Argument[] | null;
}

/** Rust 側 `domain::ReferenceSummary`（参照用に読み込んだ NodeSet 1 つ分の要約） */
export interface ReferenceSummary {
  /** 読み込んだファイルの名前 */
  name: string;
  /** この NodeSet が定義する名前空間（モデル）の URI */
  namespaceUri: string;
  /** 含まれる型（ObjectType・VariableType・DataType・ReferenceType）の数 */
  typeCount: number;
  /** 編集中の NodeSet にこの名前空間があり、型を使えるか */
  available: boolean;
  /** アプリに同梱した NodeSet か（外せない） */
  bundled?: boolean;
}

/** Rust 側 `domain::MissingModel`（参照用に読み込まれていない、または求める版より古い RequiredModel） */
export interface MissingModel {
  modelUri: string;
  version?: string;
  publicationDate?: string;
  /** 読み込んだ NodeSet が求める版より古いときの、その PublicationDate */
  loadedPublicationDate?: string;
}

/** Rust 側 `domain::ReferenceView`（参照用 NodeSet と、そこから使える型） */
export interface ReferenceView {
  nodesets: ReferenceSummary[];
  /** 編集中の NodeSet の名前空間番号に直した型。参照・Value・定義は持たない */
  nodes: UANode[];
  /** 編集中の NodeSet の RequiredModel のうち、読み込んでいない（または古い）もの */
  missingModels: MissingModel[];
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
  /** 参照用に読み込んだ NodeSet（編集・保存の対象ではない） */
  references: ReferenceView;
}

/** 値の型（Rust 側 `xml::typed_value::TypeLayout`） */
export type TypeLayout =
  /** 組み込みスカラー型 */
  | { kind: 'scalar'; typeName: string }
  /** 列挙型（値は Int32 の文字列） */
  | { kind: 'enum'; name: string; choices: EnumChoice[] }
  | { kind: 'structure'; name: string; fields: FieldLayout[] };

export interface EnumChoice {
  name: string;
  value: number;
}

/** Structure のフィールド 1 つの型 */
export interface FieldLayout {
  name: string;
  /** 省略できるか */
  optional: boolean;
  /** 1 次元配列か */
  isArray: boolean;
  layout: TypeLayout;
}

/** 型に沿った値（Rust 側 `xml::typed_value::Value`） */
export type Value =
  | { kind: 'scalar'; text: string }
  | { kind: 'array'; items: Value[] }
  /** フィールドの値（定義の順。省略したフィールドは null） */
  | { kind: 'structure'; fields: (Value | null)[] }
  /** 多次元配列（要素は最後の次元が最も速く変わる順） */
  | { kind: 'matrix'; dimensions: number[]; items: Value[] };

/** 値の次元 */
export type Rank = 'scalar' | 'array' | 'matrix';

/** 値を表示・編集できる形（Rust 側 `domain::ValueView`） */
export type ValueView =
  /** 組み込み型のスカラー値（文字列で入力する） */
  | { kind: 'scalar'; text: string }
  /** DataType の定義に沿って編集する値（値がまだ無ければ `value` は無い） */
  | { kind: 'typed'; layout: TypeLayout; rank: Rank; value?: Value };

/** Rust 側 `domain::ValueEdit`（Value の変更方法） */
export type ValueEdit =
  | { kind: 'keep' }
  | { kind: 'clear' }
  | { kind: 'scalar'; text: string }
  | { kind: 'typed'; value: Value };

/** 値と DataType を持つノード */
export type VariableNode = Extract<UANode, { nodeClass: 'Variable' | 'VariableType' }>;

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
  | { type: 'addTopLevelNode'; nodeClass: NodeClass; browseName: string; supertype?: string }
  | { type: 'addNamespaceMetadata' }
  | { type: 'changeSupertype'; nodeId: string; supertype: string }
  | ({ type: 'updateNodeMetadata'; nodeId: string } & NodeMetadata)
  | ({ type: 'updateAccess'; nodeId: string } & AccessAttributes)
  | ({ type: 'setDesignNotes'; nodeId: string } & DesignNotes)
  | { type: 'addState'; nodeId: string; browseName: string; number?: number; initial: boolean }
  | {
      type: 'addTransition';
      nodeId: string;
      browseName: string;
      number?: number;
      from: string;
      to: string;
    }
  | { type: 'setEventNotifier'; nodeId: string; eventNotifier: number }
  | { type: 'setExecutable'; nodeId: string; executable: boolean }
  | { type: 'addTypeMembers'; nodeId: string; members: MemberChoice[] }
  | ({ type: 'updateVariable'; nodeId: string } & VariableUpdate)
  | { type: 'setModellingRule'; nodeId: string; rule?: ModellingRule }
  | ({ type: 'updateAnalogProperties'; nodeId: string } & AnalogUpdate)
  | ({ type: 'updateTypeAttributes'; nodeId: string } & TypeAttributesUpdate)
  | {
      type: 'instantiate';
      typeId: string;
      /** 省略時は型の DefaultInstanceBrowseName */
      browseName?: string;
      parent?: { nodeId: string; referenceType: string };
    }
  | {
      type: 'updateMethodArguments';
      nodeId: string;
      direction: ArgumentDirection;
      arguments: Argument[];
    }
  | { type: 'updateDataTypeDefinition'; nodeId: string; fields: DataTypeField[] }
  | { type: 'updateModelInfo'; namespaceUris: string[]; models: ModelTableEntry[] }
  | { type: 'deleteNode'; nodeId: string }
  | { type: 'duplicateNode'; nodeId: string }
  | { type: 'moveNode'; nodeId: string; parent: { nodeId: string; referenceType: string } }
  | { type: 'deleteNodes' | 'duplicateNodes'; nodeIds: string[] }
  | { type: 'moveNodes'; nodeIds: string[]; parent: { nodeId: string; referenceType: string } }
  | { type: 'moveNodesInto'; nodeIds: string[]; parent: string }
  | { type: 'changeNodeId'; nodeId: string; newNodeId: string }
  | { type: 'renumberNodes'; nodeIds: string[]; first: string }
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
  /** 多すぎて描かなかった隣接ノードの数 */
  omitted: number;
}

/** Rust 側 `commands::RestoreReport`（前回読み込んでいた参照用 NodeSet を読み込み直した結果） */
/** Rust 側 `commands::SampleNodeSet`（開いた同梱のサンプル NodeSet。保存先はまだ無い） */
export interface SampleNodeSet {
  /** サンプルのファイル名 */
  name: string;
  view: EditorView;
}

/** Rust 側 `commands::ImportedModelDesign`（ModelDesign から作った NodeSet。保存先はまだ無い） */
export interface ImportedModelDesign {
  /** 保存するときの既定のファイル名 */
  name: string;
  view: EditorView;
  /** 解決できなかった名前 */
  unresolved: string[];
}

/** Rust 側 `commands::ImportSource`（ノードを選んで取り込む元の NodeSet） */
export interface ImportSource {
  /** ファイル名 */
  name: string;
  nodes: UANode[];
  tree: TreeItem[];
}

/** 新規ノードを親に結び付ける階層参照（Rust 側 `domain::ParentLink`） */
export interface ParentLink {
  nodeId: string;
  /** 親 → 子の階層参照型 */
  referenceType: string;
}

/** CSV の行のノードを作れない理由（Rust 側 `domain::CsvProblem`） */
export type CsvProblem =
  | { kind: 'unknownNodeClass' | 'invalidBrowseName' | 'invalidNodeId'; value: string }
  | { kind: 'invalidParent' | 'invalidTypeDefinition'; value: string }
  | { kind: 'ambiguousParent' | 'invalidModellingRule'; value: string }
  | { kind: 'modellingRuleOnType' }
  | { kind: 'invalidColumn'; column: string; value: string }
  | { kind: 'duplicateNodeId' | 'parentNotFound'; nodeId: string }
  | { kind: 'emptyBrowseName' | 'needsParent' | 'circularParent' }
  | { kind: 'parentHasProblems'; line: number };

/** CSV の 1 行から作るノード（Rust 側 `domain::CsvRow`） */
export interface CsvRow {
  /** CSV の行番号（見出しを含めて 1 から） */
  line: number;
  nodeClass: string;
  /** 作るノードの NodeId（問題があって作らない行には無い） */
  nodeId?: string;
  browseName: string;
  /** 親（型なら上位の型） */
  parent?: string;
  /** 付ける ModellingRule（型の子と、その子孫には、指定が無ければ Mandatory） */
  modellingRule?: ModellingRule;
  problems: CsvProblem[];
}

/** CSV に合わせて NodeId を変えるノード（Rust 側 `domain::AssignedNodeId`） */
export interface AssignedNodeId {
  symbolicName: string;
  from: string;
  to: string;
}

/** CSV の番号を、ほかのノードがすでに使っている（Rust 側 `domain::NodeIdConflict`） */
export interface NodeIdConflict {
  symbolicName: string;
  /** 割り当てたい NodeId */
  nodeId: string;
}

/** UA-ModelCompiler 形式の NodeId 一覧 CSV に合わせた NodeId の割り当て（Rust 側 `domain::NodeIdAssignment`） */
export interface NodeIdAssignment {
  /** NodeId を変えるノード */
  assigned: AssignedNodeId[];
  /** 同じ SymbolicName・NodeClass のノードが無い行の SymbolicName */
  unmatched: string[];
  /** 合うノードが複数あり、どれか決められない行の SymbolicName */
  ambiguous: string[];
  conflicts: NodeIdConflict[];
  /** 読めなかった行の番号（1 始まり） */
  invalidLines: number[];
}

/** ノードの違いの種類（比べたファイルから見た、開いている NodeSet の変化。Rust 側 `domain::DiffKind`） */
export type DiffKind = 'added' | 'removed' | 'changed';

/** 属性・参照 1 つの違い（Rust 側 `domain::AttributeChange`） */
export interface AttributeChange {
  /** 属性名（参照なら `Reference`） */
  attribute: string;
  /** 比べたファイルでの値 */
  before?: string;
  /** 開いている NodeSet での値 */
  after?: string;
}

/** ノード 1 つの違い（Rust 側 `domain::NodeDiff`） */
export interface NodeDiff {
  kind: DiffKind;
  /** 開いている NodeSet の表記の NodeId（その名前空間が無ければ `nsu=<URI>;...`） */
  nodeId: string;
  nodeClass: NodeClass;
  browseName: string;
  changes?: AttributeChange[];
}

/** 開いている NodeSet と別のファイルを比べた結果（Rust 側 `commands::NodeSetComparison`） */
export interface NodeSetComparison {
  /** 比べたファイルの名前 */
  name: string;
  nodes: NodeDiff[];
}

/** 書き出す表の形式（Rust 側 `domain::ExportFormat`） */
export type ExportFormat =
  | 'csv'
  | 'markdown'
  | 'nodeSet'
  | 'xmlSchema'
  | 'jsonSchema'
  | 'modelDesign'
  | 'binarySchema';

export interface RestoreReport {
  /** 読み込み直した NodeSet のファイル名 */
  loaded: string[];
  /** 読み込めなかった（そのため今後は読み込まない）もの */
  failed: { path: string; error: CommandError }[];
  /** NodeSet を開いていて、読み込み直したものがあれば、それを加えたエディタの状態 */
  view?: EditorView;
}
