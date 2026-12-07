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

/** Rust 側 `domain::analog::AnalogView`。プロパティが無い（読めない）ものは省略 */
export interface AnalogView {
  engineeringUnits?: EuInformation;
  euRange?: Range;
  instrumentRange?: Range;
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
  | { type: 'addTopLevelNode'; nodeClass: NodeClass; browseName: string }
  | ({ type: 'updateVariable'; nodeId: string } & VariableUpdate)
  | { type: 'setModellingRule'; nodeId: string; rule?: ModellingRule }
  | ({ type: 'updateAnalogProperties'; nodeId: string } & AnalogView)
  | ({ type: 'updateTypeAttributes'; nodeId: string } & TypeAttributesUpdate)
  | {
      type: 'instantiate';
      typeId: string;
      browseName: string;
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
  | { kind: 'duplicateNodeId' | 'parentNotFound'; nodeId: string }
  | { kind: 'emptyBrowseName' | 'needsParent' }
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
  | 'modelDesign';

export interface RestoreReport {
  /** 読み込み直した NodeSet のファイル名 */
  loaded: string[];
  /** 読み込めなかった（そのため今後は読み込まない）もの */
  failed: { path: string; error: CommandError }[];
  /** NodeSet を開いていて、読み込み直したものがあれば、それを加えたエディタの状態 */
  view?: EditorView;
}
