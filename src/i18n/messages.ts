import type {
  CsvProblem,
  DiffKind,
  Reference,
  Severity,
  ValidationIssue,
  ValidationRule,
} from '../types/nodeset';
import type { CommandError } from '../types/errors';
import type { MenuAction } from '../services/tauriClient';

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

/** 新しい Backend が未知の `code` を返したときは英語の文をそのまま使う */
const untranslated = (error: never) => (error as CommandError).message;
/** 新しい種類の検証の問題が増えて訳が無いときは、バックエンドの英語のメッセージを出す */
const untranslatedIssue = (issue: never) => (issue as ValidationIssue).message;

/**
 * 英語の文言。OPC UA の属性名（NodeClass, BrowseName など）は仕様上の用語のため、
 * どの言語でも翻訳しない
 */
const en = {
  language: 'Language',
  copyTitle: 'Copy the selected nodes with their children (⌘C)',
  pasteUnder: (label: string) => `Paste under ${label} (⌘V)`,
  pasteAtTopLevel: 'Paste at the top level (⌘V)',
  nodesCopied: (count: number) => (count === 1 ? 'Copied 1 node' : `Copied ${count} nodes`),
  nodesPasted: (count: number) => (count === 1 ? 'Pasted 1 node' : `Pasted ${count} nodes`),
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
  inheritedMembers: 'Inherited members',
  inheritedFrom: 'Inherited from',
  loadingInheritedMembers: 'Loading inherited members…',
  failedToLoadInheritedMembers: (message: string) => `Failed to load inherited members: ${message}`,
  noInheritedMembers:
    'No inherited members. Load the NodeSets of the supertypes as reference NodeSets to see theirs.',
  treeViews: 'Tree views',
  nodesTab: 'Nodes',
  typesTab: 'Type hierarchy',
  loadingTypes: 'Loading type hierarchy…',
  failedToLoadTypes: (message: string) => `Failed to load type hierarchy: ${message}`,
  noTypes: 'This NodeSet defines no types',
  abstractMark: 'abstract',
  showReferenceTypes: 'Show types of reference NodeSets',
  viewType: (label: string) => `View ${label}`,
  loadingType: 'Loading type…',
  failedToLoadType: (message: string) => `Failed to load type: ${message}`,
  referenceTypeReadOnly: 'Type of a reference NodeSet (read-only)',
  typeMembers: 'Members',
  noTypeMembers: 'This type has no members',
  validationIssues: (count: number) => `Validation issues (${count})`,
  issue: (issue: ValidationIssue): string => {
    switch (issue.kind) {
      case 'duplicateNodeId':
        return `NodeId ${issue.nodeId} is defined ${issue.count} times`;
      case 'unresolvedReference':
        return `${issue.nodeId} has a ${issue.referenceType} reference to missing node ${issue.target}`;
      case 'missingTypeDefinition':
        return `${issue.nodeId} has no type definition`;
      case 'invalidTypeDefinition':
        return `The type definition ${issue.typeDefinition} of ${issue.nodeId} is not a matching type`;
      case 'unknownDataType':
        return `${issue.nodeId} uses the unknown DataType ${issue.dataType}${
          issue.field === undefined ? '' : ` in field ${issue.field}`
        }`;
      case 'missingMandatoryChild':
        return `${issue.nodeId} lacks the mandatory child ${issue.browseName} of ${issue.typeDefinition}`;
      case 'duplicateBrowseName':
        return `${issue.nodeId} has ${issue.count} children named ${issue.browseName}`;
      case 'declarationMismatch':
        return `The ${issue.attribute} ${issue.actual} of ${issue.nodeId} does not match ${issue.expected} of its declaration ${issue.declaration}`;
      case 'valueTypeMismatch':
        return `The Value of ${issue.nodeId} is written as ${issue.valueType}, which does not match its DataType ${issue.dataType}`;
      case 'invalidRange':
        return `The range of ${issue.nodeId} has a low limit ${issue.low} above its high limit ${issue.high}`;
      case 'missingModellingRule':
        return `${issue.nodeId} is a child of the type or instance declaration ${issue.parent} but has no ModellingRule`;
      default:
        return untranslatedIssue(issue);
    }
  },
  nodes: 'Nodes',
  noNodes: 'No nodes',
  searchNodes: 'Search nodes',
  searchPlaceholder: 'Name or NodeId',
  matchCount: (count: number) => (count === 1 ? '1 match' : `${count} matches`),
  noMatches: 'No matching nodes',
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
  defaultInstanceName: 'Empty: the default name of the type',
  deleteNode: 'Delete node',
  duplicateNode: 'Duplicate node',
  moveNode: 'Move to another parent',
  newParent: 'New parent',
  selectedNodes: (count: number) => `${count} nodes selected`,
  multiSelectHint: 'Command-click to add or remove nodes, Shift-click to select a range.',
  duplicateNodes: (count: number) => `Duplicate ${count} nodes`,
  deleteNodes: (count: number) => `Delete ${count} nodes`,
  moveNodes: (count: number) => `Move ${count} nodes to another parent`,
  cannotMoveSelection: 'Only Objects, Variables and Methods can be moved together',
  move: 'Move',
  changeNodeIdTitle: 'Change NodeId',
  newNodeId: 'New NodeId',
  changeNodeIdHelp:
    'References, ParentNodeId, DataType, aliases and NodeIds inside values that point to this node follow the change.',
  change: 'Change',
  renumberTitle: (count: number) =>
    count === 1 ? 'Renumber with children' : `Renumber ${count} nodes with children`,
  firstNodeId: 'First NodeId',
  renumberHelp:
    'Numbers go up from the first NodeId, parents before their children. Numbers that other nodes use are skipped.',
  renumber: 'Renumber',
  addReference: 'Add reference',
  newNodeSetTitle: 'New NodeSet',
  namespaceUri: 'Namespace URI',
  create: 'Create',
  cancel: 'Cancel',
  untitled: 'Untitled',
  created: 'Created a new NodeSet',
  addNode: 'Add node',
  defaultTypeDefinition: 'Default',
  addTypeMembers: 'Add members of the type',
  addMembers: 'Add members',
  declaredBy: 'Declared by',
  placeholderChildName: (browseName: string) => `BrowseName of the new ${browseName}`,
  failedToLoadTypeMembers: (message: string) =>
    `Failed to load the members of the type: ${message}`,
  supertype: 'Supertype',
  defaultSupertype: (nodeId: string) => `Default (${nodeId})`,
  actions: 'Actions',
  removeReference: 'Remove',
  referenceBundled: 'Bundled',
  removeReferenceLabel: ({ referenceType, target }: Reference) =>
    `Remove the ${referenceType} reference to ${target}`,
  referenceGraph: 'Reference graph',
  graphOmitted: (n: number) => `${n} more connected nodes are not shown`,
  commandError: (error: CommandError): string => {
    switch (error.code) {
      case 'readFailed':
        return error.reason === 'notFound'
          ? `${error.path} was not found`
          : error.reason === 'permissionDenied'
            ? `You do not have permission to read ${error.path}`
            : `Failed to read ${error.path}: ${error.detail}`;
      case 'writeFailed':
        return error.reason === 'notFound'
          ? `The folder to save ${error.path} in was not found`
          : error.reason === 'permissionDenied'
            ? `You do not have permission to write ${error.path}`
            : `Failed to write ${error.path}: ${error.detail}`;
      case 'noDocument':
        return 'No NodeSet is open';
      case 'notSavedYet':
        return 'This NodeSet has not been saved yet. Choose where to save it';
      case 'emptyContent':
        return 'The file is empty';
      case 'nothingToUndo':
        return 'Nothing to undo';
      case 'nothingToRedo':
        return 'Nothing to redo';
      case 'emptyDataType':
        return 'The DataType is empty';
      case 'emptyReferenceType':
        return 'The reference type is empty';
      case 'emptySelection':
        return 'No nodes are selected';
      case 'emptyNamespaceUri':
        return 'The namespace URI is empty';
      case 'nodeNotFound':
        return `Node ${error.nodeId} was not found`;
      case 'duplicateNodeId':
        return `NodeId ${error.nodeId} already exists`;
      case 'parentNotFound':
        return `Parent node ${error.nodeId} was not found`;
      case 'notAVariable':
        return `Node ${error.nodeId} is not a Variable or VariableType`;
      case 'notAType':
        return `Node ${error.nodeId} is not an ObjectType or VariableType`;
      case 'notATypeNode':
        return `Node ${error.nodeId} is not an ObjectType, VariableType, DataType or ReferenceType`;
      case 'noModellingRule':
        return `Only Objects, Variables and Methods have a ModellingRule (${error.nodeId})`;
      case 'symmetricWithInverseName':
        return `Symmetric reference type ${error.nodeId} cannot have an InverseName`;
      case 'lowAboveHigh':
        return `${error.name}: Low (${error.low}) is greater than High (${error.high})`;
      case 'abstractType':
        return `${error.nodeId} is an abstract type and cannot be instantiated`;
      case 'noDefaultBrowseName':
        return `The type ${error.nodeId} has no DefaultInstanceBrowseName, so the instance needs a BrowseName`;
      case 'translationNeedsLocale':
        return 'A translation needs a locale';
      case 'noOwnNamespace':
        return 'The NodeSet has no namespace of its own';
      case 'duplicateLocale':
        return `There is more than one text for the locale ${error.locale}`;
      case 'invalidSamplingInterval':
        return `MinimumSamplingInterval “${error.value}” is not a number of milliseconds (0 or more, or -1)`;
      case 'invalidRole':
        return `Role “${error.role}” is not a NodeId or an alias`;
      case 'duplicateRole':
        return `There is more than one permission for the role ${error.role}`;
      case 'notAnObject':
        return `Node ${error.nodeId} is not an Object`;
      case 'notAnEventType':
        return `Node ${error.nodeId} is not an ObjectType, so it cannot be a generated event`;
      case 'notAStateMachine':
        return `Node ${error.nodeId} is not an ObjectType, so it cannot have States and Transitions`;
      case 'notAState':
        return `Node ${error.nodeId} is not a State of this state machine`;
      case 'initialStateExists':
        return `The state machine already has the initial state ${error.nodeId}`;
      case 'numberInUse':
        return `The number ${error.number} is already used`;
      case 'childNameInUse':
        return `There is already a child named ${error.browseName}`;
      case 'notAnInstance':
        return `Node ${error.nodeId} is not an Object or Variable`;
      case 'memberNotFound':
        return `The type of ${error.nodeId} has no member ${error.browseName} to add`;
      case 'memberAlreadyExists':
        return `${error.nodeId} already has a child named ${error.browseName}`;
      case 'placeholderNeedsName':
        return `A child made from the placeholder ${error.browseName} needs a BrowseName`;
      case 'supertypeCycle':
        return `${error.nodeId} cannot be a subtype of itself or of one of its subtypes`;
      case 'supertypeClassMismatch':
        return `${error.supertype} is not the same kind of type as ${error.nodeId}`;
      case 'notAMethod':
        return `Node ${error.nodeId} is not a Method`;
      case 'emptyArgumentName':
        return 'An argument has no name';
      case 'duplicateArgumentName':
        return `There is more than one argument named ${error.name}`;
      case 'invalidDataType':
        return `DataType ${error.dataType} is not a NodeId, an alias or a built-in type`;
      case 'notADataType':
        return `Node ${error.nodeId} is not a DataType`;
      case 'noDefinition':
        return `DataType ${error.nodeId} is not a Structure, Union, Enumeration or OptionSet`;
      case 'emptyFieldName':
        return 'A field has no name';
      case 'duplicateFieldName':
        return `There is more than one field named ${error.name}`;
      case 'missingFieldValue':
        return `Field ${error.name} has no value`;
      case 'duplicateFieldValue':
        return `More than one field has the value ${error.value}`;
      case 'enumStringsNeedSequentialValues':
        return 'EnumStrings can only hold the values 0, 1, 2, … in order';
      case 'targetNotFound':
        return `Target node ${error.nodeId} was not found`;
      case 'cannotMove':
        return `Only Objects, Variables and Methods can be moved (${error.nodeId})`;
      case 'moveIntoOwnSubtree':
        return `${error.nodeId} cannot be moved under itself or one of its children`;
      case 'cannotPasteInto':
        return `Nodes cannot be pasted under ${error.nodeId}`;
      case 'nodeIdOutsideModel':
        return `NodeId ${error.nodeId} is not in a namespace of the model`;
      case 'notNumericNodeId':
        return `Renumbering starts from a numeric NodeId such as ns=1;i=1000, not ${error.nodeId}`;
      case 'noFreeNumbers':
        return `There are not enough free numbers after ${error.nodeId}`;
      case 'menuFailed':
        return `Failed to update the menu: ${error.detail}`;
      case 'windowFailed':
        return `Failed to open the window: ${error.detail}`;
      case 'malformedXml':
        return `The XML is malformed: ${error.detail}`;
      case 'unexpectedRoot':
        return `This is not a NodeSet2.xml file (the root element is ${error.element}, not UANodeSet)`;
      case 'notModelDesign':
        return `This is not a ModelDesign file (the root element is ${error.element}, not ModelDesign)`;
      case 'missingAttribute':
        return `<${error.element}> is missing the required attribute ${error.attribute}`;
      case 'invalidAttribute':
        return `<${error.element}> has an invalid ${error.attribute}: ${error.value}`;
      case 'invalidNodeId':
        return `${error.value} is not a valid NodeId`;
      case 'invalidQualifiedName':
        return `${error.value} is not a valid QualifiedName`;
      case 'invalidArrayDimensions':
        return `ArrayDimensions ${error.value} is not valid`;
      case 'noTopLevelPlacement':
        return `${error.nodeClass} nodes cannot be added at the top level`;
      case 'referenceNotLoaded':
        return `No reference NodeSet defines ${error.uri}`;
      case 'noImportSource':
        return 'Open the NodeSet to import nodes from first';
      case 'nothingCopied':
        return 'Copy nodes first';
      case 'cloudNoApiKey':
        return 'Set the API key of the UA Cloud Library first';
      case 'cloudUnauthorized':
        return 'The UA Cloud Library did not accept the API key';
      case 'cloudNotFound':
        return `The UA Cloud Library has no NodeSet ${error.identifier}`;
      case 'cloudNoNodeSetXml':
        return `The UA Cloud Library sent no NodeSet XML for ${error.identifier}`;
      case 'cloudStatus':
        return `The UA Cloud Library answered with HTTP status ${error.status}`;
      case 'cloudConnection':
        return `Could not connect to the UA Cloud Library: ${error.detail}`;
      case 'cloudInvalidResponse':
        return `The UA Cloud Library sent an answer that could not be read: ${error.detail}`;
      case 'cloudKeyStore':
        return `Could not use the Keychain for the API key: ${error.detail}`;
      case 'csvEmpty':
        return 'The CSV file has no header row';
      case 'csvMissingColumn':
        return `The CSV file has no ${error.column} column`;
      case 'csvUnterminatedQuote':
        return `A quoted value starting on line ${error.line} is not closed`;
      case 'noNodesToAdd':
        return 'No row of the CSV file can be added';
      case 'noNodeIdsToAssign':
        return 'No node of the CSV file needs a new NodeId';
      case 'invalidValueRank':
        return `ValueRank ${error.valueRank} is not valid`;
      case 'unsupportedValue':
        return `This kind of value cannot be edited (DataType ${error.dataType})`;
      case 'invalidValue':
        return error.value === ''
          ? `An empty value is not a valid ${error.typeName} value`
          : `${error.value} is not a valid ${error.typeName} value`;
      case 'duplicateReference':
        return `${error.nodeId} already has a ${error.referenceType} reference to ${error.target}`;
      case 'referenceNotFound':
        return `${error.nodeId} has no ${error.referenceType} reference to ${error.target}`;
      case 'reservedNamespaceUri':
        return `${error.uri} is the namespace of the OPC UA base model`;
      case 'duplicateNamespaceUri':
        return `There is more than one namespace ${error.uri}`;
      case 'namespaceNotInModel':
        return `Namespace ${error.uri} is not in the namespace table of the model. Add it in Model info`;
      case 'namespaceInUse':
        return `Namespace ${error.index} (${error.uri}) is still in use and cannot be removed`;
      case 'emptyModelUri':
        return 'A model has no URI';
      case 'unknownModelUri':
        return `Model ${error.uri} is not one of the namespaces of the NodeSet`;
      case 'duplicateModelUri':
        return `There is more than one model ${error.uri}`;
      case 'invalidPublicationDate':
        return `${error.value} is not a date and time such as 2026-07-30T00:00:00Z`;
      default:
        return untranslated(error);
    }
  },
  variableAttributes: (nodeClass: string) => `${nodeClass} attributes`,
  typeAttributes: 'Type attributes',
  methodAttributes: 'Method attributes',
  moreAttributes: 'More attributes',
  accessAndPermissions: 'Access and permissions',
  stateMachine: 'State machine',
  states: 'States',
  transitions: 'Transitions',
  noStates: 'No states yet',
  elementNumber: 'Number',
  nextNumber: 'Next number',
  initialState: 'Initial state',
  initialMark: 'Initial',
  fromState: 'From',
  toState: 'To',
  addState: 'Add state',
  addTransition: 'Add transition',
  designNotes: 'Design notes',
  designNotesHelp:
    'Items for the design document only. They are saved as a NodeWeaver extension of the node and added to exported CSV and Markdown tables.',
  designNoteFields: {
    owner: 'Owner',
    updateCycle: 'Update cycle',
    retention: 'Retention',
    errorCondition: 'Error condition',
    verification: 'Verification',
    remarks: 'Remarks',
  },
  namespaceDefault: 'Namespace default',
  accessRestrictionsHint: 'Bits: 1 SigningRequired, 2 EncryptionRequired, 4 SessionRequired',
  roleOf: (n: number) => `Role ${n}`,
  permissionOfRole: (permission: string, n: number) => `${permission} of role ${n}`,
  addRolePermission: 'Add role permission',
  removeRolePermission: (n: number) => `Remove role permission ${n}`,
  translationsOf: (attribute: string) => `${attribute} translations`,
  translationLocale: (attribute: string, n: number) => `${attribute} locale ${n}`,
  translationText: (attribute: string, n: number) => `${attribute} text ${n}`,
  addTranslation: (attribute: string) => `Add ${attribute} translation`,
  removeTranslation: (attribute: string, n: number) => `Remove ${attribute} translation ${n}`,
  analogProperties: 'Analog item properties',
  searchUnits: 'Search units',
  noUnit: 'None',
  setRange: (name: string) => `Set ${name}`,
  keepUnit: 'Keep as is',
  unreadableProperty:
    'This property has no value, or one that cannot be read. It is kept as is unless you change it here',
  noModellingRule: 'None',
  valueNotEditable: 'Values of this kind cannot be edited here; it is shown as XML',
  setValue: 'Set a value',
  addItem: 'Add item',
  itemLabel: (n: number) => `Item ${n}`,
  removeItem: (n: number) => `Remove item ${n}`,
  noItems: 'No items',
  applyTypeFirst: 'Apply the DataType and ValueRank first to edit this value',
  includeField: (name: string) => `Include ${name}`,
  dimensionLabel: (n: number) => `Dimension ${n}`,
  tooManyMatrixItems: (max: number) =>
    `The size was not changed: a multi-dimensional array can have up to ${max} items here.`,
  matrixTooLarge: (size: string, max: number) =>
    `This array (${size}) has more than ${max} items, so it cannot be edited here. The value is kept as it is.`,
  noArguments: 'No arguments',
  addArgument: 'Add argument',
  removeArgument: (n: number) => `Remove argument ${n}`,
  moveArgumentUp: (n: number) => `Move argument ${n} up`,
  moveArgumentDown: (n: number) => `Move argument ${n} down`,
  argumentsNotEditable:
    'These arguments are not stored as a list of Arguments, so they cannot be edited here',
  noFields: 'No fields',
  addField: 'Add field',
  removeField: (n: number) => `Remove field ${n}`,
  moveFieldUp: (n: number) => `Move field ${n} up`,
  moveFieldDown: (n: number) => `Move field ${n} down`,
  modelInfoTitle: 'Model info',
  addNamespaceMetadata: 'Create NamespaceMetadata',
  namespaceMetadataHelp:
    'Creates the NamespaceMetadata object of this namespace (NamespaceUri, NamespaceVersion, NamespacePublicationDate, …) under Namespaces of the Server from the applied model info. If it already exists, its version and publication date are updated.',
  namespaces: 'Namespaces',
  noNamespaces: 'No namespaces',
  namespaceLabel: (index: number) => `Namespace ${index}`,
  addNamespace: 'Add namespace',
  removeNamespace: (index: number) => `Remove namespace ${index}`,
  models: 'Models',
  noModels: 'No models',
  modelLabel: (uri: string) => `Model ${uri}`,
  addModel: 'Add model',
  removeModel: (uri: string) => `Remove model ${uri}`,
  requiredModels: 'Required models',
  noRequiredModels: 'No required models',
  addRequiredModel: 'Add required model',
  removeRequiredModel: (n: number) => `Remove required model ${n}`,
  cloudLibraryTitle: 'UA Cloud Library',
  cloudLibraryHelp:
    'Search the NodeSets published in the UA Cloud Library of the OPC Foundation, and load one as a reference NodeSet or import nodes from it. An API key of the UA Cloud Library is needed; it is kept in the Keychain of this Mac.',
  apiKey: 'API key',
  apiKeySet: 'An API key is set.',
  apiKeyMissing: 'No API key is set.',
  saveApiKey: 'Save API key',
  deleteApiKey: 'Delete API key',
  cloudKeywords: 'Keywords',
  search: 'Search',
  cloudBusy: 'Contacting the UA Cloud Library…',
  cloudNoResults: 'No NodeSets were found.',
  cloudTitleColumn: 'Title',
  useAsReference: 'Load as reference',
  useAsReferenceOf: (title: string) => `Load ${title} as a reference`,
  importFromCloud: 'Import nodes…',
  importFromCloudOf: (title: string) => `Import nodes from ${title}`,
  showMore: 'Show more',
  cloudReferenceLoaded: (title: string) => `Loaded ${title} from the UA Cloud Library as a reference`,
  validationOptionsTitle: 'Validation settings',
  validationOptionsHelp:
    'Choose which checks run and whether their problems are errors or warnings. The settings are kept for the next time you start the app.',
  validationRuleColumn: 'Check',
  validationRunColumn: 'Run',
  validationSeverityColumn: 'Severity',
  validationRules: {
    duplicateNodeId: 'Duplicate NodeIds',
    unresolvedReference: 'References to missing nodes',
    missingTypeDefinition: 'Missing type definitions',
    invalidTypeDefinition: 'Type definitions of the wrong kind',
    unknownDataType: 'Unknown DataTypes',
    missingMandatoryChild: 'Missing mandatory children',
    duplicateBrowseName: 'Children with the same BrowseName',
    declarationMismatch: 'DataType or ValueRank differing from the type',
    valueTypeMismatch: 'Value not matching the DataType',
    invalidRange: 'Range with Low above High',
    missingModellingRule: 'Children of types without a ModellingRule',
  } as Record<ValidationRule, string>,
  runRule: (name: string) => `Run ${name}`,
  ruleSeverity: (name: string) => `Severity of ${name}`,
  severities: { error: 'Error', warning: 'Warning' } as Record<Severity, string>,
  restoreDefaults: 'Restore defaults',
  referenceNodeSetsTitle: 'Reference NodeSets',
  referenceNodeSetsHelp:
    'Types of these NodeSets can be chosen as DataTypes and reference targets. They are not edited or saved. The OPC UA base NodeSet (Opc.Ua.NodeSet2.xml) is bundled, so the standard types can be chosen without loading it.',
  noReferenceNodeSets: 'No reference NodeSets are loaded',
  file: 'File',
  namespace: 'Namespace',
  typeCount: 'Types',
  state: 'Status',
  referenceAvailable: 'Available',
  referenceUnavailable: 'Add this namespace in Model info to use its types',
  removeReferenceNodeSet: (name: string) => `Remove ${name}`,
  loadReferenceNodeSet: 'Load NodeSet…',
  missingModelsTitle: 'Missing required models',
  missingModelsHelp:
    'Load the NodeSets of these models to use their types and to check the model against them.',
  modelNotLoaded: 'Not loaded',
  modelOutdated: (loaded: string) => `The loaded NodeSet is older (${loaded})`,
  missingModelsNotice: (count: number) =>
    count === 1
      ? '1 required model NodeSet is missing or outdated'
      : `${count} required model NodeSets are missing or outdated`,
  checkReferenceNodeSets: 'Check reference NodeSets',
  referencesRestored: (count: number) =>
    `Reloaded ${count} reference NodeSet${count === 1 ? '' : 's'}`,
  referencesNotRestored: (reasons: string) =>
    `Could not reload these reference NodeSets, so they will no longer be loaded: ${reasons}`,
  exportNodesTitle: 'Export nodes',
  exportNodesHelp:
    'Write the nodes as a table to open in a spreadsheet or paste into a document. NodeSet2 XML also writes the nodes they depend on (types, supertypes, DataTypes and ReferenceTypes), so the file can be opened on its own. XML Schema and JSON Schema describe the DataTypes (structures, unions, enumerations and OptionSets) of the chosen nodes in the OPC UA XML and JSON encodings. ModelDesign XML is the input of UA-ModelCompiler. Binary Schema is the type dictionary (.bsd) of the DataTypes, which tools such as open62541 need to generate code for them.',
  exportScope: 'Nodes',
  exportSelected: (count: number) => `Selected nodes and their descendants (${count})`,
  exportAll: 'All nodes',
  exportFormat: 'Format',
  exportReleaseStatus: 'ReleaseStatus',
  exportReleaseStatusHelp:
    'Leaving out Draft or Deprecated nodes also leaves out the nodes that need them: their children, subtypes and instances, and Variables of their DataTypes. Save always writes every node.',
  includeReleaseStatus: (status: string, count: number) => `Include ${status} nodes (${count})`,
  exportButton: 'Export…',
  exported: (fileName: string) => `Exported to ${fileName}`,
  csvNodesTitle: 'Add nodes from CSV',
  csvNodesHelp:
    'Each row of the CSV makes one node. Use the columns of an exported table: NodeClass and BrowseName are required; NodeId, DisplayName, Parent, ReferenceType, TypeDefinition, DataType, Description and ModellingRule are optional. Parent may also be the BrowseName of another row, so an ObjectType can be made with its children; NodeClass Property makes a Variable of PropertyType. Children of types get the Mandatory ModellingRule unless the row says otherwise (None for no rule). Variables may also have ValueRank, AccessLevel (Read, Write, ReadWrite or a number), EngineeringUnits (a UNECE code such as CEL, or its symbol), EURange (low..high) and Value (for the built-in scalar DataTypes; arrays are separated with commas).',
  csvSummary: (adding: number, skipped: number) =>
    `${adding === 0 ? 'No nodes' : adding === 1 ? '1 node' : `${adding} nodes`} will be added.` +
    (skipped > 0
      ? ` ${skipped === 1 ? '1 row has' : `${skipped} rows have`} problems and ${skipped === 1 ? 'is' : 'are'} skipped.`
      : ''),
  csvLine: 'Line',
  csvParent: 'Parent',
  csvProblems: 'Problems',
  addCsvNodes: (count: number) => `Add ${count} node${count === 1 ? '' : 's'}`,
  chooseAnotherFile: 'Choose another file…',
  csvNodesAdded: (count: number, fileName: string) =>
    `Added ${count} node${count === 1 ? '' : 's'} from ${fileName}`,
  nodeIdAssignmentTitle: 'Assign NodeIds from CSV',
  nodeIdAssignmentHelp:
    'Each line of a UA-ModelCompiler NodeId CSV file is “SymbolicName,Number,NodeClass”. The SymbolicName of a child is joined to its parent with “_”, as in BoilerType_Drum_Level. Nodes with the same SymbolicName and NodeClass get the numeric NodeId of that line, and references to them are changed too.',
  nodeIdUnchanged: 'Every NodeId already matches the CSV file.',
  currentNodeId: 'Current NodeId',
  nodeIdsUnmatched: (names: string[]) => `No node matches: ${names.join(', ')}`,
  nodeIdsAmbiguous: (names: string[]) => `More than one node matches: ${names.join(', ')}`,
  nodeIdConflict: (nodeId: string, name: string) => `${nodeId} is used by another node: ${name}`,
  nodeIdInvalidLines: (lines: number[]) => `Lines that could not be read: ${lines.join(', ')}`,
  assignNodeIds: (count: number) => `Change ${count} NodeId${count === 1 ? '' : 's'}`,
  nodeIdsAssigned: (count: number, fileName: string) =>
    `Changed ${count} NodeId${count === 1 ? '' : 's'} to match ${fileName}`,
  comparisonTitle: (name: string) => `Differences from ${name}`,
  comparisonSummary: (added: number, removed: number, changed: number) =>
    `${added} added, ${removed} removed, ${changed} changed`,
  comparisonHelp:
    'Changes in the open NodeSet compared with the chosen file: added nodes are only in the open NodeSet, removed nodes only in the chosen file. NodeIds inside Values are compared as written.',
  noDifferences: 'No differences.',
  diffFilter: 'Show',
  diffAll: 'All',
  diffKinds: { added: 'Added', removed: 'Removed', changed: 'Changed' } as Record<DiffKind, string>,
  diffKindColumn: 'Change',
  diffDetailsColumn: 'Differences',
  compareAgain: 'Compare again',
  diffAddedValue: (attribute: string) => `${attribute} (added)`,
  diffRemovedValue: (attribute: string) => `${attribute} (removed)`,
  compared: (name: string, count: number) =>
    `Compared with ${name}: ${count === 0 ? 'no differences' : count === 1 ? '1 node differs' : `${count} nodes differ`}`,
  csvProblem: (problem: CsvProblem): string => {
    switch (problem.kind) {
      case 'unknownNodeClass':
        return `Unknown NodeClass ${problem.value}`;
      case 'emptyBrowseName':
        return 'BrowseName is empty';
      case 'invalidBrowseName':
        return `BrowseName ${problem.value} is not valid`;
      case 'invalidNodeId':
        return `NodeId ${problem.value} is not valid`;
      case 'duplicateNodeId':
        return `NodeId ${problem.nodeId} is already used`;
      case 'invalidParent':
        return `Parent ${problem.value} is neither a NodeId nor the BrowseName of a row`;
      case 'ambiguousParent':
        return `More than one row has the BrowseName ${problem.value}, so the parent is unclear`;
      case 'invalidModellingRule':
        return `Unknown ModellingRule ${problem.value}`;
      case 'modellingRuleOnType':
        return 'Types cannot have a ModellingRule';
      case 'invalidColumn':
        return `${problem.column} ${problem.value} cannot be used`;
      case 'parentNotFound':
        return `Parent ${problem.nodeId} was not found`;
      case 'needsParent':
        return 'A Method needs a parent';
      case 'circularParent':
        return 'Its parents lead back to this row';
      case 'parentHasProblems':
        return `The parent row (line ${problem.line}) has problems`;
      case 'invalidTypeDefinition':
        return `TypeDefinition ${problem.value} is not a NodeId`;
    }
  },
  notSavedYet: 'Not saved yet',
  importNodesTitle: 'Import nodes',
  importNodesHelp:
    'Choose nodes of another NodeSet. They are copied with their children and get new NodeIds in this NodeSet.',
  chooseImportSource: 'Choose NodeSet…',
  noImportSource: 'Choose the NodeSet to import nodes from',
  importParent: 'Parent',
  importParentPlaceholder: 'Default: instances under Objects, types under their supertype',
  importButton: 'Import',
  nodesImported: (count: number) =>
    count === 1
      ? 'Imported 1 node with its children'
      : `Imported ${count} nodes with their children`,
  close: 'Close',
  help: 'Help',
  openSample: 'Open sample NodeSet',
  menuBar: 'Menu bar',
  menuTitles: { file: 'File', edit: 'Edit', model: 'Model', help: 'Help' },
  /** メニューの項目（macOS のメニューバーと同じ表記。Rust 側 `menu::action_label`） */
  menuItems: {
    new: 'New…',
    open: 'Open NodeSet…',
    save: 'Save',
    saveAs: 'Save As…',
    importNodes: 'Import nodes…',
    exportNodes: 'Export…',
    addFromCsv: 'Add from CSV…',
    openModelDesign: 'Open ModelDesign…',
    compare: 'Compare…',
    undo: 'Undo',
    redo: 'Redo',
    copyNodes: 'Copy Nodes',
    pasteNodes: 'Paste Nodes',
    duplicate: 'Duplicate Nodes',
    remove: 'Delete Nodes',
    search: 'Find Nodes',
    modelInfo: 'Model info…',
    referenceNodeSets: 'Reference NodeSets…',
    cloudLibrary: 'Search UA Cloud Library…',
    validationOptions: 'Validation settings…',
    networkView: 'Open Network View',
    exportNodeIds: 'Export NodeId CSV…',
    assignNodeIds: 'Assign NodeIds from CSV…',
    help: 'NodeWeaver Help',
    openSample: 'Open Sample NodeSet',
    clearRecent: 'Clear Menu',
  } satisfies Record<MenuAction, string>,
  menuOpenRecent: 'Open Recent',
  /** ネットワーク図のウインドウ */
  network: {
    title: 'Network view',
    windowTitle: (fileName: string) => `${fileName} — Network view`,
    figure: 'Network of nodes',
    loading: 'Loading the nodes…',
    summary: (shown: number, total: number) => `${shown} of ${total} nodes shown`,
    unresolved: (count: number) =>
      count === 1
        ? '1 reference points to a node that is not loaded'
        : `${count} references point to nodes that are not loaded`,
    edgeLabelsHidden: 'Reference names are hidden while many references are shown',
    expandAll: 'Expand all',
    collapseAll: 'Collapse all',
    relayout: 'Rearrange',
    reload: 'Reload',
    exportPng: 'Export PNG…',
    pngExported: (fileName: string) => `Exported ${fileName}`,
    expandAllDialog: (count: number): ConfirmDialog => ({
      title: 'Expand all',
      message: `This shows ${count} nodes and may be slow. Expand all?`,
      okLabel: 'Expand',
      cancelLabel: 'Cancel',
    }),
    search: 'Find nodes',
    searchPlaceholder: 'Find nodes (2 or more letters)',
    noMatch: 'No nodes found',
    properties: 'Properties',
    selectHint: 'Click a node to see its details',
    namespace: 'Namespace',
    origin: 'Defined in',
    ownNode: 'This NodeSet',
    referenceNode: 'Reference NodeSet',
    description: 'Description',
    references: 'References',
    noReferences: 'None',
    showNode: (label: string) => `Show ${label}`,
    legend: 'Legend',
    nodeClasses: 'NodeClass',
    referenceTypes: 'Reference types',
    otherReferences: 'Others',
    legendHint: 'Click a node marked ＋n to show or hide its children',
    hiddenChildren: (count: number) => `${count} hidden children`,
  },
  sampleOpened: (fileName: string) => `Opened the sample ${fileName}. Choose where to save it`,
  modelDesignOpened: (fileName: string, source: string, unresolved: string[]) =>
    unresolved.length === 0
      ? `Made ${fileName} from ${source}. Choose where to save it`
      : `Made ${fileName} from ${source}. ${unresolved.length} names could not be resolved: ${unresolved.join(', ')}`,
  helpTitle: 'NodeWeaver Help',
  helpIntro:
    'NodeWeaver designs and edits OPC UA information models (NodeSet2.xml). To try it out, open the sample NodeSet.',
  helpSections: [
    {
      heading: 'Getting started',
      items: [
        'The menus at the top of the window and in the Mac menu bar hold the same commands. In the File menu, open a NodeSet2.xml with “Open NodeSet…”, or create an empty NodeSet for a namespace URI with “New…”. “Open Recent” lists the files you opened or saved recently.',
        'Help ▸ Open Sample NodeSet opens a small boiler plant model. Saving it asks where to save it.',
        '“Save” (⌘S) writes your changes back; “Save As…” (⇧⌘S) writes them to another file.',
      ],
    },
    {
      heading: 'Tree and search',
      items: [
        'The tree on the left shows the nodes along their hierarchical references. Click ▸ to expand and a label to select.',
        '⌘-click adds or removes a node from the selection, and Shift-click selects a range.',
        'Type part of a BrowseName, DisplayName or NodeId in the search box (⌘F) to filter the tree. Enter selects the first match.',
        '↑ and ↓ move to the previous and next node, → expands or goes to the first child, and ← collapses or goes to the parent.',
      ],
    },
    {
      heading: 'Editing nodes',
      items: [
        'The Attributes tab edits attributes such as the DisplayName, the DataType, ValueRank and Value of Variables, the EventNotifier of Objects, the Executable attribute and the arguments of Methods and the definition of DataTypes. “More attributes” edits the SymbolicName, ReleaseStatus (Draft, Deprecated), Category and Documentation, and the translations of the DisplayName and Description (further locales). “Access and permissions” edits the WriteMask, UserWriteMask, AccessRestrictions and RolePermissions of a node, and the MinimumSamplingInterval of Variables.',
        'Instance declarations under a type have a ModellingRule (Mandatory, Optional or a placeholder). Types have IsAbstract, and reference types also have Symmetric and an InverseName.',
        'Analog items (AnalogItemType and the like) have EngineeringUnits, chosen from the UNECE units, and an EURange and InstrumentRange.',
        '“Add child” creates a child. Choosing a type creates an instance of it with its instance declarations, including the mandatory members of the Interfaces the type implements (add a HasInterface reference to the type to implement one). Only mandatory members are created: “Add members of the type” on the new instance adds the optional ones you choose, and children made from placeholders (enter the BrowseName of the child). To add an AddIn, choose HasAddIn as the reference type and the type of the AddIn; leave the BrowseName empty to use the default name of the type (DefaultInstanceBrowseName).',
        'The form under the tree adds top-level nodes, such as types and objects under Objects. When you add a type, “Supertype” sets the type it derives from (a type of a reference NodeSet, or the NodeId of a standard type such as i=2041). “Supertype” in the details of a type changes it later.',
        '“Add reference” adds a reference, and “Remove” in the reference list removes one.',
        'For events and alarms, add HasNotifier or HasEventSource from the Object that reports events (its EventNotifier gets SubscribeToEvents), GeneratesEvent or AlwaysGeneratesEvent from a type or Method to the EventType (an ObjectType whose supertype is BaseEventType, i=2041), and HasCondition to an alarm or its type.',
        '“Change NodeId” gives a node another NodeId, and everything that points to it follows. “Renumber with children” numbers the selected nodes and their children from a NodeId you choose.',
        'The Graph tab draws the references of the selected node.',
      ],
    },
    {
      heading: 'Moving, copying and deleting',
      items: [
        'Drag a node onto another node to move it there with its children.',
        '⌘C copies the selected nodes, and ⌘V pastes them under the selected node, or at the top level if nothing is selected. You can open another NodeSet and paste there.',
        '⌘D duplicates and Delete deletes after asking. ⌘Z undoes any of these.',
      ],
    },
    {
      heading: 'Types and other NodeSets',
      items: [
        '“Reference NodeSets…” in the Model menu loads the NodeSets of required models, such as DI, so that you can use their types and validate against them. They are loaded again the next time you start the app. “Search UA Cloud Library…” finds NodeSets published by the OPC Foundation and loads them as reference NodeSets or imports nodes from them, using your API key of the UA Cloud Library. “Validation settings…” chooses which checks run and whether their problems are errors or warnings.',
        'The “Type hierarchy” tab above the tree shows the types of the NodeSet under their supertypes. The details of a type list the members it inherits from its supertypes and Interfaces, and which type each comes from. An ObjectType whose supertype is FiniteStateMachineType (i=2771) gets a “State machine” section, which lists its States and Transitions and adds new ones (a StateType or InitialStateType Object with its StateNumber, and a TransitionType Object with its TransitionNumber and its FromState and ToState references). “Show types of reference NodeSets” adds the types of the bundled base NodeSet and the loaded reference NodeSets to the tree; choosing one shows its attributes and members (read-only).',
        '“Open Network View” in the Model menu opens a second window that draws the nodes of the NodeSet and of the reference NodeSets as a network. Clicking a node marked ＋n shows or hides its children; the panel on the right shows its attributes and references, and clicking a reference shows the node at the other end. The search box finds a node by name or NodeId and brings it into view. Nodes can be dragged, and “Rearrange” lays them out again. “Export PNG…” saves the nodes that are shown as an image. The window follows the edits when it gets focus.',
        'In the File menu, “Import nodes…” copies nodes with their children from another NodeSet.',
        '“Export…” writes a table of the nodes as CSV or Markdown, the chosen nodes with the nodes they depend on as a new NodeSet2 XML, their DataTypes as an XML Schema or a JSON Schema, the nodes as a UA-ModelCompiler ModelDesign XML, or their DataTypes as an OPC Binary type dictionary (.bsd) for tools such as open62541, optionally leaving out Draft or Deprecated nodes, and “Add from CSV…” creates nodes from the rows of a CSV file, including ObjectTypes with their Properties, Variables and Methods.',
        '“Open ModelDesign…” makes a new NodeSet from a UA-ModelCompiler ModelDesign XML file. Instances get the Mandatory children of their types, and the status bar lists the names that could not be resolved.',
        '“Compare…” lists the differences between the open NodeSet and another file.',
        '“Model info…” in the Model menu edits the namespace URIs and the model table.',
        '“Export NodeId CSV…” writes the numeric NodeIds as a UA-ModelCompiler NodeId CSV file (SymbolicName, Number, NodeClass), and “Assign NodeIds from CSV…” changes NodeIds to match such a file, for example to keep the NodeIds of an earlier release.',
      ],
    },
    {
      heading: 'Validation',
      items: [
        'The model is checked after every change, and problems are listed at the bottom. Click one to select its node.',
      ],
    },
  ],
  helpShortcutsTitle: 'Keyboard shortcuts',
  helpShortcutKeys: 'Keys',
  helpShortcutAction: 'Action',
  helpShortcuts: [
    { keys: '⌘S', action: 'Save' },
    { keys: '⇧⌘S', action: 'Save As' },
    { keys: '⌘Z', action: 'Undo' },
    { keys: '⇧⌘Z', action: 'Redo' },
    { keys: '⌘C', action: 'Copy the selected nodes' },
    { keys: '⌘V', action: 'Paste under the selected node' },
    { keys: '⌘D', action: 'Duplicate the selected nodes' },
    { keys: 'Delete / ⌫', action: 'Delete the selected nodes' },
    { keys: '⌘F', action: 'Search nodes' },
    { keys: '↑ ↓', action: 'Previous or next node' },
    { keys: '→ ←', action: 'Expand or collapse, child or parent' },
    { keys: 'Home / End', action: 'First or last node' },
    { keys: '⇧⌘/', action: 'Open the Help menu, then choose NodeWeaver Help' },
  ],
  deleteDialog: (label: string): ConfirmDialog => ({
    title: 'Delete node',
    message: `Delete "${label}"? References to this node will also be removed.`,
    okLabel: 'Delete',
    cancelLabel: 'Cancel',
  }),
  deleteNodesDialog: (count: number): ConfirmDialog => ({
    title: 'Delete nodes',
    message: `Delete ${count} nodes? References to these nodes will also be removed.`,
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
  copyTitle: '選んだノードを子孫ごとコピー（⌘C）',
  pasteUnder: (label) => `${label} の下に貼り付け（⌘V）`,
  pasteAtTopLevel: '最上位に貼り付け（⌘V）',
  nodesCopied: (count) => `${count} 件のノードをコピーしました`,
  nodesPasted: (count) => `${count} 件のノードを貼り付けました`,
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
  inheritedMembers: '継承した子ノード',
  inheritedFrom: '継承元',
  loadingInheritedMembers: '継承した子ノードを読み込み中…',
  failedToLoadInheritedMembers: (message) => `継承した子ノードを読み込めませんでした: ${message}`,
  noInheritedMembers:
    '継承した子ノードはありません。上位の型の NodeSet を参照用に読み込むと、その子ノードも表示されます。',
  treeViews: 'ツリーの表示',
  nodesTab: 'ノード',
  typesTab: '型階層',
  loadingTypes: '型階層を読み込み中…',
  failedToLoadTypes: (message) => `型階層を読み込めませんでした: ${message}`,
  noTypes: 'この NodeSet は型を定義していません',
  abstractMark: '抽象',
  showReferenceTypes: '参照用 NodeSet の型も表示',
  viewType: (label) => `${label} を表示`,
  loadingType: '型を読み込み中…',
  failedToLoadType: (message) => `型を読み込めませんでした: ${message}`,
  referenceTypeReadOnly: '参照用 NodeSet の型（閲覧のみ）',
  typeMembers: 'メンバー',
  noTypeMembers: 'この型にはメンバーがありません',
  validationIssues: (count) => `検証の問題 (${count})`,
  issue: (issue) => {
    switch (issue.kind) {
      case 'duplicateNodeId':
        return `NodeId ${issue.nodeId} が ${issue.count} 回定義されています`;
      case 'unresolvedReference':
        return `${issue.nodeId} の ${issue.referenceType} 参照先 ${issue.target} が見つかりません`;
      case 'missingTypeDefinition':
        return `${issue.nodeId} に型定義（HasTypeDefinition）がありません`;
      case 'invalidTypeDefinition':
        return `${issue.nodeId} の型定義 ${issue.typeDefinition} はノードの種類に合う型ではありません`;
      case 'unknownDataType':
        return issue.field === undefined
          ? `${issue.nodeId} の DataType ${issue.dataType} が見つかりません`
          : `${issue.nodeId} のフィールド ${issue.field} の DataType ${issue.dataType} が見つかりません`;
      case 'missingMandatoryChild':
        return `${issue.nodeId} に型 ${issue.typeDefinition} の Mandatory な子 ${issue.browseName} がありません`;
      case 'duplicateBrowseName':
        return `${issue.nodeId} の子に BrowseName ${issue.browseName} が ${issue.count} 個あります`;
      case 'declarationMismatch':
        return `${issue.nodeId} の ${issue.attribute} ${issue.actual} は、型の宣言 ${issue.declaration} の ${issue.expected} と合いません`;
      case 'valueTypeMismatch':
        return `${issue.nodeId} の Value は ${issue.valueType} として書かれていて、DataType ${issue.dataType} と合いません`;
      case 'invalidRange':
        return `${issue.nodeId} の範囲は下限 ${issue.low} が上限 ${issue.high} より大きくなっています`;
      case 'missingModellingRule':
        return `${issue.nodeId} は型またはインスタンス宣言 ${issue.parent} の子ですが、ModellingRule がありません`;
      default:
        return untranslatedIssue(issue);
    }
  },
  nodes: 'ノード',
  noNodes: 'ノードがありません',
  searchNodes: 'ノードを検索',
  searchPlaceholder: '名前または NodeId',
  matchCount: (count) => `${count} 件`,
  noMatches: '一致するノードはありません',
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
  defaultInstanceName: '空なら型の既定の名前',
  deleteNode: 'ノードを削除',
  duplicateNode: 'ノードを複製',
  moveNode: '別の親へ移動',
  newParent: '移動先の親',
  selectedNodes: (count) => `${count} 件のノードを選択中`,
  multiSelectHint: '⌘ クリックでノードを追加・解除し、Shift クリックで範囲を選べます。',
  duplicateNodes: (count) => `${count} 件のノードを複製`,
  deleteNodes: (count) => `${count} 件のノードを削除`,
  moveNodes: (count) => `${count} 件のノードを別の親へ移動`,
  cannotMoveSelection: 'まとめて移動できるのは Object・Variable・Method だけです',
  move: '移動',
  changeNodeIdTitle: 'NodeId の変更',
  newNodeId: '新しい NodeId',
  changeNodeIdHelp:
    'このノードを指す参照・ParentNodeId・DataType・Alias・値の中の NodeId も書き換えます。',
  change: '変更',
  renumberTitle: (count) =>
    count === 1 ? '子孫ごと番号を振り直す' : `${count} 件のノードを子孫ごと振り直す`,
  firstNodeId: '最初の NodeId',
  renumberHelp:
    '最初の NodeId から、親・子の順に番号を振ります。ほかのノードが使っている番号は飛ばします。',
  renumber: '振り直す',
  addReference: '参照を追加',
  newNodeSetTitle: '新しい NodeSet',
  namespaceUri: '名前空間 URI',
  create: '作成',
  cancel: 'キャンセル',
  untitled: '無題',
  created: '新しい NodeSet を作成しました',
  addNode: 'ノードを追加',
  defaultTypeDefinition: '既定',
  addTypeMembers: '型のメンバーを追加',
  addMembers: 'メンバーを追加',
  declaredBy: '宣言元',
  placeholderChildName: (browseName) => `新しい ${browseName} の BrowseName`,
  failedToLoadTypeMembers: (message) => `型のメンバーを読み込めませんでした: ${message}`,
  supertype: '上位の型',
  defaultSupertype: (nodeId: string) => `既定 (${nodeId})`,
  actions: '操作',
  removeReference: '削除',
  referenceBundled: '同梱',
  removeReferenceLabel: ({ referenceType, target }) => `${target} への ${referenceType} 参照を削除`,
  referenceGraph: '参照関係図',
  graphOmitted: (n) => `ほかに ${n} 個のつながったノードがあります（図には出していません）`,
  commandError: (error) => {
    switch (error.code) {
      case 'readFailed':
        return error.reason === 'notFound'
          ? `${error.path} が見つかりません`
          : error.reason === 'permissionDenied'
            ? `${error.path} を読み込む権限がありません`
            : `${error.path} を読み込めませんでした: ${error.detail}`;
      case 'writeFailed':
        return error.reason === 'notFound'
          ? `${error.path} の保存先のフォルダが見つかりません`
          : error.reason === 'permissionDenied'
            ? `${error.path} に書き込む権限がありません`
            : `${error.path} に書き込めませんでした: ${error.detail}`;
      case 'noDocument':
        return 'NodeSet が開かれていません';
      case 'notSavedYet':
        return 'この NodeSet はまだ保存されていません。保存先を選んでください';
      case 'emptyContent':
        return 'ファイルが空です';
      case 'nothingToUndo':
        return '取り消す操作はありません';
      case 'nothingToRedo':
        return 'やり直す操作はありません';
      case 'emptyDataType':
        return 'DataType が空です';
      case 'emptyReferenceType':
        return '参照の種類が空です';
      case 'emptySelection':
        return 'ノードが選択されていません';
      case 'emptyNamespaceUri':
        return '名前空間 URI が空です';
      case 'nodeNotFound':
        return `ノード ${error.nodeId} が見つかりません`;
      case 'duplicateNodeId':
        return `NodeId ${error.nodeId} はすでに存在します`;
      case 'parentNotFound':
        return `親ノード ${error.nodeId} が見つかりません`;
      case 'notAVariable':
        return `ノード ${error.nodeId} は Variable でも VariableType でもありません`;
      case 'notAType':
        return `ノード ${error.nodeId} は ObjectType でも VariableType でもありません`;
      case 'notATypeNode':
        return `ノード ${error.nodeId} は ObjectType・VariableType・DataType・ReferenceType のどれでもありません`;
      case 'noModellingRule':
        return `ModellingRule を持てるのは Object・Variable・Method だけです（${error.nodeId}）`;
      case 'symmetricWithInverseName':
        return `対称な参照型 ${error.nodeId} には InverseName を設定できません`;
      case 'lowAboveHigh':
        return `${error.name}: Low（${error.low}）が High（${error.high}）より大きくなっています`;
      case 'abstractType':
        return `${error.nodeId} は抽象型のため、インスタンスを作れません`;
      case 'noDefaultBrowseName':
        return `型 ${error.nodeId} には DefaultInstanceBrowseName が無いので、インスタンスの BrowseName が要ります`;
      case 'translationNeedsLocale':
        return '翻訳にはロケールが要ります';
      case 'noOwnNamespace':
        return 'この NodeSet には自身の名前空間がありません';
      case 'duplicateLocale':
        return `ロケール ${error.locale} の文が複数あります`;
      case 'invalidSamplingInterval':
        return `MinimumSamplingInterval「${error.value}」はミリ秒の数（0 以上、または -1）ではありません`;
      case 'invalidRole':
        return `ロール「${error.role}」は NodeId でも Alias でもありません`;
      case 'duplicateRole':
        return `ロール ${error.role} の権限が複数あります`;
      case 'notAnObject':
        return `ノード ${error.nodeId} は Object ではありません`;
      case 'notAnEventType':
        return `ノード ${error.nodeId} は ObjectType ではないので、発生するイベントにできません`;
      case 'notAStateMachine':
        return `ノード ${error.nodeId} は ObjectType ではないので、State と Transition を持てません`;
      case 'notAState':
        return `ノード ${error.nodeId} は、このステートマシンの State ではありません`;
      case 'initialStateExists':
        return `このステートマシンには、すでに最初の状態 ${error.nodeId} があります`;
      case 'numberInUse':
        return `番号 ${error.number} はすでに使われています`;
      case 'childNameInUse':
        return `${error.browseName} という名前の子がすでにあります`;
      case 'notAnInstance':
        return `ノード ${error.nodeId} は Object でも Variable でもありません`;
      case 'memberNotFound':
        return `${error.nodeId} の型には、追加できるメンバー ${error.browseName} がありません`;
      case 'memberAlreadyExists':
        return `${error.nodeId} には、すでに ${error.browseName} という子があります`;
      case 'placeholderNeedsName':
        return `Placeholder ${error.browseName} から作る子には BrowseName が要ります`;
      case 'supertypeCycle':
        return `${error.nodeId} を、自身やその下位の型の下位の型にはできません`;
      case 'supertypeClassMismatch':
        return `${error.supertype} は ${error.nodeId} と同じ種類の型ではありません`;
      case 'notAMethod':
        return `ノード ${error.nodeId} は Method ではありません`;
      case 'emptyArgumentName':
        return '名前のない引数があります';
      case 'duplicateArgumentName':
        return `${error.name} という名前の引数が複数あります`;
      case 'invalidDataType':
        return `DataType ${error.dataType} は NodeId・Alias・組み込み型のいずれでもありません`;
      case 'notADataType':
        return `ノード ${error.nodeId} は DataType ではありません`;
      case 'noDefinition':
        return `DataType ${error.nodeId} は Structure・Union・Enumeration・OptionSet のいずれでもありません`;
      case 'emptyFieldName':
        return '名前のないフィールドがあります';
      case 'duplicateFieldName':
        return `${error.name} という名前のフィールドが複数あります`;
      case 'missingFieldValue':
        return `フィールド ${error.name} に値がありません`;
      case 'duplicateFieldValue':
        return `値 ${error.value} のフィールドが複数あります`;
      case 'enumStringsNeedSequentialValues':
        return 'EnumStrings を持つ列挙型の値は 0, 1, 2, … と順に並べる必要があります';
      case 'targetNotFound':
        return `参照先のノード ${error.nodeId} が見つかりません`;
      case 'cannotMove':
        return `移動できるのは Object・Variable・Method だけです（${error.nodeId}）`;
      case 'moveIntoOwnSubtree':
        return `${error.nodeId} を自分自身やその子孫の下へは移動できません`;
      case 'cannotPasteInto':
        return `${error.nodeId} の下にはノードを貼り付けられません`;
      case 'nodeIdOutsideModel':
        return `NodeId ${error.nodeId} はモデルの名前空間にありません`;
      case 'notNumericNodeId':
        return `番号の振り直しは ns=1;i=1000 のような数値の NodeId から始めます（${error.nodeId} は数値ではありません）`;
      case 'noFreeNumbers':
        return `${error.nodeId} 以降に空いている番号が足りません`;
      case 'menuFailed':
        return `メニューを更新できませんでした: ${error.detail}`;
      case 'windowFailed':
        return `ウインドウを開けませんでした: ${error.detail}`;
      case 'malformedXml':
        return `XML の形式が正しくありません: ${error.detail}`;
      case 'unexpectedRoot':
        return `NodeSet2.xml ではありません（ルート要素が UANodeSet ではなく ${error.element} です）`;
      case 'notModelDesign':
        return `ModelDesign のファイルではありません（ルート要素が ModelDesign ではなく ${error.element} です）`;
      case 'missingAttribute':
        return `<${error.element}> に必須の属性 ${error.attribute} がありません`;
      case 'invalidAttribute':
        return `<${error.element}> の ${error.attribute} が正しくありません: ${error.value}`;
      case 'invalidNodeId':
        return `${error.value} は NodeId として正しくありません`;
      case 'invalidQualifiedName':
        return `${error.value} は QualifiedName として正しくありません`;
      case 'invalidArrayDimensions':
        return `ArrayDimensions ${error.value} は正しくありません`;
      case 'noTopLevelPlacement':
        return `${error.nodeClass} ノードは最上位に追加できません`;
      case 'referenceNotLoaded':
        return `${error.uri} を定義する参照 NodeSet は読み込まれていません`;
      case 'noImportSource':
        return '先にノードを取り込む NodeSet を開いてください';
      case 'nothingCopied':
        return '先にノードをコピーしてください';
      case 'cloudNoApiKey':
        return '先に UA Cloud Library の API キーを設定してください';
      case 'cloudUnauthorized':
        return 'UA Cloud Library が API キーを受け付けませんでした';
      case 'cloudNotFound':
        return `UA Cloud Library に NodeSet ${error.identifier} はありません`;
      case 'cloudNoNodeSetXml':
        return `UA Cloud Library から ${error.identifier} の NodeSet XML が届きませんでした`;
      case 'cloudStatus':
        return `UA Cloud Library が HTTP ステータス ${error.status} を返しました`;
      case 'cloudConnection':
        return `UA Cloud Library に接続できませんでした: ${error.detail}`;
      case 'cloudInvalidResponse':
        return `UA Cloud Library の応答を読めませんでした: ${error.detail}`;
      case 'cloudKeyStore':
        return `API キーのためにキーチェーンを使えませんでした: ${error.detail}`;
      case 'csvEmpty':
        return 'CSV ファイルに見出しの行がありません';
      case 'csvMissingColumn':
        return `CSV ファイルに ${error.column} の列がありません`;
      case 'csvUnterminatedQuote':
        return `${error.line} 行目から始まる引用符が閉じていません`;
      case 'noNodesToAdd':
        return 'CSV に追加できる行がありません';
      case 'noNodeIdsToAssign':
        return 'CSV に合わせて NodeId を変えるノードがありません';
      case 'invalidValueRank':
        return `ValueRank ${error.valueRank} は正しくありません`;
      case 'unsupportedValue':
        return `この種類の値は編集できません（DataType ${error.dataType}）`;
      case 'invalidValue':
        return error.value === ''
          ? `空の値は ${error.typeName} の値として正しくありません`
          : `${error.value} は ${error.typeName} の値として正しくありません`;
      case 'duplicateReference':
        return `${error.nodeId} には ${error.target} への ${error.referenceType} 参照がすでにあります`;
      case 'referenceNotFound':
        return `${error.nodeId} には ${error.target} への ${error.referenceType} 参照がありません`;
      case 'reservedNamespaceUri':
        return `${error.uri} は OPC UA の基本モデルの名前空間のため使えません`;
      case 'duplicateNamespaceUri':
        return `名前空間 ${error.uri} が複数あります`;
      case 'namespaceNotInModel':
        return `名前空間 ${error.uri} がモデルの名前空間にありません。モデル情報で追加してください`;
      case 'namespaceInUse':
        return `名前空間 ${error.index}（${error.uri}）はまだ使われているので削除できません`;
      case 'emptyModelUri':
        return 'URI が空のモデルがあります';
      case 'unknownModelUri':
        return `モデル ${error.uri} は NodeSet の名前空間ではありません`;
      case 'duplicateModelUri':
        return `モデル ${error.uri} が複数あります`;
      case 'invalidPublicationDate':
        return `${error.value} は 2026-07-30T00:00:00Z のような日時ではありません`;
      default:
        return untranslated(error);
    }
  },
  variableAttributes: (nodeClass) => `${nodeClass} の属性`,
  typeAttributes: '型の属性',
  methodAttributes: 'Method の属性',
  moreAttributes: 'そのほかの属性',
  accessAndPermissions: 'アクセスと権限',
  stateMachine: 'ステートマシン',
  states: '状態',
  transitions: '遷移',
  noStates: '状態はまだありません',
  elementNumber: '番号',
  nextNumber: '次の番号',
  initialState: '最初の状態',
  initialMark: '初期',
  fromState: '遷移元',
  toState: '遷移先',
  addState: '状態を追加',
  addTransition: '遷移を追加',
  designNotes: '設計メモ',
  designNotesHelp:
    '設計書だけに書く項目です。ノードの NodeWeaver の拡張（Extensions）として保存し、CSV・Markdown の表にも書き出します。',
  designNoteFields: {
    owner: '担当',
    updateCycle: '更新周期',
    retention: '保持性',
    errorCondition: 'エラー条件',
    verification: '検証方法',
    remarks: '備考',
  },
  namespaceDefault: '名前空間の既定',
  accessRestrictionsHint: 'ビット: 1 SigningRequired、2 EncryptionRequired、4 SessionRequired',
  roleOf: (n) => `ロール ${n}`,
  permissionOfRole: (permission, n) => `ロール ${n} の ${permission}`,
  addRolePermission: 'ロールの権限を追加',
  removeRolePermission: (n) => `ロールの権限 ${n} を削除`,
  translationsOf: (attribute) => `${attribute} の翻訳`,
  translationLocale: (attribute, n) => `${attribute} のロケール ${n}`,
  translationText: (attribute, n) => `${attribute} の文 ${n}`,
  addTranslation: (attribute) => `${attribute} の翻訳を追加`,
  removeTranslation: (attribute, n) => `${attribute} の翻訳 ${n} を削除`,
  analogProperties: 'アナログ値のプロパティ',
  searchUnits: '単位を検索',
  noUnit: 'なし',
  setRange: (name) => `${name} を設定する`,
  keepUnit: '今のまま残す',
  unreadableProperty:
    'このプロパティには値が無いか、読めない値が入っています。ここで変えなければ、そのまま残します',
  noModellingRule: 'なし',
  valueNotEditable: 'この種類の値はここでは編集できません（XML のまま表示しています）',
  setValue: '値を設定する',
  addItem: '要素を追加',
  itemLabel: (n) => `要素 ${n}`,
  removeItem: (n) => `要素 ${n} を削除`,
  noItems: '要素はありません',
  applyTypeFirst: 'この値を編集するには、先に DataType と ValueRank を適用してください',
  includeField: (name) => `${name} を含める`,
  dimensionLabel: (n) => `次元 ${n}`,
  tooManyMatrixItems: (max) =>
    `大きさを変えていません。ここで編集できる多次元配列の要素は、合わせて ${max} 個までです。`,
  matrixTooLarge: (size, max) =>
    `この配列（${size}）は要素が ${max} 個を超えるため、ここでは編集できません。値はそのまま残ります。`,
  noArguments: '引数はありません',
  addArgument: '引数を追加',
  removeArgument: (n) => `引数 ${n} を削除`,
  moveArgumentUp: (n) => `引数 ${n} を上へ移動`,
  moveArgumentDown: (n) => `引数 ${n} を下へ移動`,
  argumentsNotEditable:
    'この引数は Argument の一覧として保存されていないため、ここでは編集できません',
  noFields: 'フィールドはありません',
  addField: 'フィールドを追加',
  removeField: (n) => `フィールド ${n} を削除`,
  moveFieldUp: (n) => `フィールド ${n} を上へ移動`,
  moveFieldDown: (n) => `フィールド ${n} を下へ移動`,
  modelInfoTitle: 'モデル情報',
  addNamespaceMetadata: 'NamespaceMetadata を作成',
  namespaceMetadataHelp:
    'この名前空間の NamespaceMetadata オブジェクト（NamespaceUri・NamespaceVersion・NamespacePublicationDate など）を、適用済みのモデル情報から Server の Namespaces の下に作ります。すでにあるときは、版と発行日を更新します。',
  namespaces: '名前空間',
  noNamespaces: '名前空間はありません',
  namespaceLabel: (index) => `名前空間 ${index}`,
  addNamespace: '名前空間を追加',
  removeNamespace: (index) => `名前空間 ${index} を削除`,
  models: 'モデル',
  noModels: 'モデルはありません',
  modelLabel: (uri) => `モデル ${uri}`,
  addModel: 'モデルを追加',
  removeModel: (uri) => `モデル ${uri} を削除`,
  requiredModels: '依存するモデル',
  noRequiredModels: '依存するモデルはありません',
  addRequiredModel: '依存するモデルを追加',
  removeRequiredModel: (n) => `依存するモデル ${n} を削除`,
  cloudLibraryTitle: 'UA Cloud Library で探す',
  cloudLibraryHelp:
    'OPC Foundation の UA Cloud Library で公開されている NodeSet を探し、参照用 NodeSet として読み込んだり、ノードを取り込んだりします。UA Cloud Library の API キーが必要です（この Mac のキーチェーンに保管します）。',
  apiKey: 'API キー',
  apiKeySet: 'API キーは設定済みです。',
  apiKeyMissing: 'API キーが設定されていません。',
  saveApiKey: 'API キーを保存',
  deleteApiKey: 'API キーを削除',
  cloudKeywords: 'キーワード',
  search: '検索',
  cloudBusy: 'UA Cloud Library と通信しています…',
  cloudNoResults: 'NodeSet は見つかりませんでした。',
  cloudTitleColumn: 'タイトル',
  useAsReference: '参照用に読み込む',
  useAsReferenceOf: (title) => `${title} を参照用に読み込む`,
  importFromCloud: 'ノードを取り込む…',
  importFromCloudOf: (title) => `${title} からノードを取り込む`,
  showMore: 'さらに表示',
  cloudReferenceLoaded: (title) => `UA Cloud Library の ${title} を参照用に読み込みました`,
  validationOptionsTitle: '検証の設定',
  validationOptionsHelp:
    '実行する検証の項目と、見つかった問題をエラーにするか警告にするかを選びます。設定は次の起動時にも使います。',
  validationRuleColumn: '項目',
  validationRunColumn: '実行',
  validationSeverityColumn: '重要度',
  validationRules: {
    duplicateNodeId: 'NodeId の重複',
    unresolvedReference: '見つからないノードへの参照',
    missingTypeDefinition: 'TypeDefinition の欠落',
    invalidTypeDefinition: '種類の合わない TypeDefinition',
    unknownDataType: '解決できない DataType',
    missingMandatoryChild: 'Mandatory な子の欠落',
    duplicateBrowseName: '子の BrowseName の重複',
    declarationMismatch: '型の宣言と合わない DataType・ValueRank',
    valueTypeMismatch: 'DataType と合わない Value',
    invalidRange: '下限が上限より大きい範囲',
    missingModellingRule: '型の子の ModellingRule の欠落',
  },
  runRule: (name) => `${name} を実行する`,
  ruleSeverity: (name) => `${name} の重要度`,
  severities: { error: 'エラー', warning: '警告' },
  restoreDefaults: '初めの設定に戻す',
  referenceNodeSetsTitle: '参照 NodeSet',
  referenceNodeSetsHelp:
    'ここで読み込んだ NodeSet の型を DataType や参照先として選べます。読み込んだ NodeSet は編集・保存しません。OPC UA の基本 NodeSet（Opc.Ua.NodeSet2.xml）は同梱しているので、読み込まなくても標準の型を選べます。',
  noReferenceNodeSets: '参照 NodeSet はまだ読み込まれていません',
  file: 'ファイル',
  namespace: '名前空間',
  typeCount: '型の数',
  state: '状態',
  referenceAvailable: '使用可能',
  referenceUnavailable: 'モデル情報でこの名前空間を追加すると型を使えます',
  removeReferenceNodeSet: (name) => `${name} を外す`,
  loadReferenceNodeSet: 'NodeSet を読み込む…',
  missingModelsTitle: '足りない RequiredModel',
  missingModelsHelp:
    'これらのモデルの NodeSet を読み込むと、その型を使えるようになり、型に照らした検証もできます。',
  modelNotLoaded: '読み込まれていません',
  modelOutdated: (loaded) => `読み込んだ NodeSet が古い版です（${loaded}）`,
  missingModelsNotice: (count) => `RequiredModel の NodeSet が ${count} 件足りません`,
  checkReferenceNodeSets: '参照 NodeSet を確認',
  referencesRestored: (count) => `参照用 NodeSet を ${count} 件読み込み直しました`,
  referencesNotRestored: (reasons) =>
    `次の参照用 NodeSet を読み込み直せなかったため、今後は読み込みません: ${reasons}`,
  exportNodesTitle: 'ノードの書き出し',
  exportNodesHelp:
    'ノードの一覧を表として書き出します。表計算ソフトで開いたり、文書に貼り付けたりできます。NodeSet2 XML では、ノードが依存するノード（型・上位の型・DataType・参照型）も書き出すので、そのファイルだけで開けます。XML Schema・JSON Schema では、選んだノードの DataType（構造体・共用体・列挙型・OptionSet）を、OPC UA の XML・JSON エンコーディングの形で書き出します。ModelDesign XML は UA-ModelCompiler の入力形式です。Binary Schema は DataType の型辞書（.bsd）で、open62541 などのツールが DataType のコードを生成するのに使います。',
  exportScope: '書き出すノード',
  exportSelected: (count) => `選んだノードとその子孫（${count} 件）`,
  exportAll: 'すべてのノード',
  exportFormat: '形式',
  exportReleaseStatus: 'ReleaseStatus（公開状態）',
  exportReleaseStatusHelp:
    'Draft・Deprecated のノードを除くと、それが無いと成り立たないノード（子孫・子型・インスタンス・その DataType の Variable）も除きます。保存では常にすべてのノードを書きます。',
  includeReleaseStatus: (status, count) => `${status} のノードを含める（${count} 件）`,
  exportButton: '書き出す…',
  exported: (fileName) => `${fileName} に書き出しました`,
  csvNodesTitle: 'CSV からノードを追加',
  csvNodesHelp:
    'CSV の 1 行から 1 つのノードを作ります。書き出した表と同じ列を使います（NodeClass と BrowseName は必須、NodeId・DisplayName・Parent・ReferenceType・TypeDefinition・DataType・Description・ModellingRule は省略できます）。Variable には ValueRank・AccessLevel（Read・Write・ReadWrite または数）・EngineeringUnits（CEL などの UNECE のコードか記号）・EURange（下限..上限）・Value（組み込みのスカラー型。配列は「,」区切り）も書けます。Parent には別の行の BrowseName も書けるので、ObjectType を子ノードごと作れます。NodeClass を Property にすると PropertyType の Variable を作ります。型の子には、行で指定しなければ ModellingRule の Mandatory を付けます（付けないときは None）。',
  csvSummary: (adding, skipped) =>
    `${adding} 件のノードを追加します。` +
    (skipped > 0 ? `${skipped} 行は問題があるため追加しません。` : ''),
  csvLine: '行',
  csvParent: '親',
  csvProblems: '問題',
  addCsvNodes: (count) => `${count} 件追加`,
  chooseAnotherFile: '別のファイルを選ぶ…',
  csvNodesAdded: (count, fileName) => `${fileName} から ${count} 件のノードを追加しました`,
  nodeIdAssignmentTitle: 'NodeId 一覧 CSV に合わせる',
  nodeIdAssignmentHelp:
    'UA-ModelCompiler の NodeId 一覧 CSV は、1 行が「SymbolicName,番号,NodeClass」です。子の SymbolicName は親の名前と「_」でつなぎます（例: BoilerType_Drum_Level）。SymbolicName と NodeClass が同じノードに、その行の番号の NodeId を割り当て、そのノードへの参照も書き換えます。',
  nodeIdUnchanged: 'すべての NodeId が CSV と同じです。',
  currentNodeId: '今の NodeId',
  nodeIdsUnmatched: (names) => `合うノードがありません: ${names.join('、')}`,
  nodeIdsAmbiguous: (names) => `合うノードが複数あります: ${names.join('、')}`,
  nodeIdConflict: (nodeId, name) => `${nodeId} はほかのノードが使っています: ${name}`,
  nodeIdInvalidLines: (lines) => `読めなかった行: ${lines.join('、')}`,
  assignNodeIds: (count) => `NodeId を ${count} 件変える`,
  nodeIdsAssigned: (count, fileName) => `${fileName} に合わせて ${count} 件の NodeId を変えました`,
  comparisonTitle: (name) => `${name} との違い`,
  comparisonSummary: (added, removed, changed) => `追加 ${added}・削除 ${removed}・変更 ${changed}`,
  comparisonHelp:
    '選んだファイルと比べた、開いている NodeSet の変化です。「追加」は開いている NodeSet にだけ、「削除」は選んだファイルにだけあるノードです。Value の中の NodeId は書かれたとおりに比べます。',
  noDifferences: '違いはありません。',
  diffFilter: '表示',
  diffAll: 'すべて',
  diffKinds: { added: '追加', removed: '削除', changed: '変更' },
  diffKindColumn: '種類',
  diffDetailsColumn: '違い',
  compareAgain: 'もう一度比べる',
  diffAddedValue: (attribute) => `${attribute}（追加）`,
  diffRemovedValue: (attribute) => `${attribute}（削除）`,
  compared: (name, count) =>
    count === 0
      ? `${name} と比べました（違いはありません）`
      : `${name} と比べました（違いのあるノード ${count} 件）`,
  csvProblem: (problem) => {
    switch (problem.kind) {
      case 'unknownNodeClass':
        return `NodeClass ${problem.value} はありません`;
      case 'emptyBrowseName':
        return 'BrowseName がありません';
      case 'invalidBrowseName':
        return `BrowseName ${problem.value} は正しくありません`;
      case 'invalidNodeId':
        return `NodeId ${problem.value} は正しくありません`;
      case 'duplicateNodeId':
        return `NodeId ${problem.nodeId} はすでに使われています`;
      case 'invalidParent':
        return `親 ${problem.value} は NodeId でも、行の BrowseName でもありません`;
      case 'ambiguousParent':
        return `BrowseName が ${problem.value} の行が複数あり、親を決められません`;
      case 'invalidModellingRule':
        return `ModellingRule ${problem.value} はありません`;
      case 'modellingRuleOnType':
        return '型には ModellingRule を付けられません';
      case 'invalidColumn':
        return `${problem.column} の ${problem.value} は使えません`;
      case 'parentNotFound':
        return `親 ${problem.nodeId} が見つかりません`;
      case 'needsParent':
        return 'Method には親が必要です';
      case 'circularParent':
        return '親をたどると、この行に戻ります';
      case 'parentHasProblems':
        return `親の行（${problem.line} 行目）に問題があります`;
      case 'invalidTypeDefinition':
        return `TypeDefinition ${problem.value} は NodeId ではありません`;
    }
  },
  notSavedYet: '未保存',
  importNodesTitle: 'ノードの取り込み',
  importNodesHelp:
    '別の NodeSet のノードを選ぶと、子孫ごと写し、この NodeSet の新しい NodeId を割り当てます。',
  chooseImportSource: '取り込み元を選ぶ…',
  noImportSource: 'ノードを取り込む NodeSet を選んでください',
  importParent: '親',
  importParentPlaceholder: '既定: インスタンスは Objects の下、型は上位の型の下',
  importButton: '取り込む',
  nodesImported: (count) => `${count} 件のノードを子孫ごと取り込みました`,
  close: '閉じる',
  help: 'ヘルプ',
  openSample: 'サンプル NodeSet を開く',
  menuBar: 'メニューバー',
  menuTitles: { file: 'ファイル', edit: '編集', model: 'モデル', help: 'ヘルプ' },
  menuItems: {
    new: '新規作成…',
    open: 'NodeSet を開く…',
    save: '保存',
    saveAs: '別名で保存…',
    importNodes: '取り込み…',
    exportNodes: '書き出し…',
    addFromCsv: 'CSV から追加…',
    openModelDesign: 'ModelDesign を開く…',
    compare: '比較…',
    undo: '取り消す',
    redo: 'やり直す',
    copyNodes: 'ノードをコピー',
    pasteNodes: 'ノードを貼り付け',
    duplicate: 'ノードを複製',
    remove: 'ノードを削除',
    search: 'ノードを検索',
    modelInfo: 'モデル情報…',
    referenceNodeSets: '参照 NodeSet…',
    cloudLibrary: 'UA Cloud Library で探す…',
    validationOptions: '検証の設定…',
    networkView: 'ネットワーク図を開く',
    exportNodeIds: 'NodeId 一覧 CSV を書き出す…',
    assignNodeIds: 'NodeId 一覧 CSV に合わせる…',
    help: 'NodeWeaver ヘルプ',
    openSample: 'サンプル NodeSet を開く',
    clearRecent: 'メニューを消去',
  },
  menuOpenRecent: '最近使ったファイルを開く',
  network: {
    title: 'ネットワーク図',
    windowTitle: (fileName: string) => `${fileName} — ネットワーク図`,
    figure: 'ノードのネットワーク図',
    loading: 'ノードを読み込んでいます…',
    summary: (shown: number, total: number) => `${total} 個のノードのうち ${shown} 個を表示`,
    unresolved: (count: number) => `読み込まれていないノードへの参照が ${count} 個あります`,
    edgeLabelsHidden: '参照が多いあいだは、参照型の名前を表示しません',
    expandAll: 'すべて展開',
    collapseAll: 'すべて折り畳む',
    relayout: '並べ直す',
    reload: '読み込み直す',
    exportPng: 'PNG を書き出す…',
    pngExported: (fileName: string) => `${fileName} を書き出しました`,
    expandAllDialog: (count: number): ConfirmDialog => ({
      title: 'すべて展開',
      message: `${count} 個のノードを表示するため、動作が重くなることがあります。すべて展開しますか？`,
      okLabel: '展開',
      cancelLabel: 'キャンセル',
    }),
    search: 'ノードを検索',
    searchPlaceholder: 'ノードを検索（2 文字以上）',
    noMatch: '該当するノードはありません',
    properties: 'プロパティ',
    selectHint: 'ノードをクリックすると詳細を表示します',
    namespace: '名前空間',
    origin: '定義元',
    ownNode: 'この NodeSet',
    referenceNode: '参照用 NodeSet',
    description: '説明',
    references: '参照の一覧',
    noReferences: 'なし',
    showNode: (label: string) => `${label} を表示`,
    legend: '凡例',
    nodeClasses: 'ノードの種類（NodeClass）',
    referenceTypes: '参照の種類',
    otherReferences: 'その他',
    legendHint: '＋n の付いたノードをクリックすると、子ノードを表示・非表示にできます',
    hiddenChildren: (count: number) => `隠れている子ノード ${count} 個`,
  },
  sampleOpened: (fileName) =>
    `サンプル ${fileName} を開きました。保存するときは保存先を選んでください`,
  modelDesignOpened: (fileName, source, unresolved) =>
    unresolved.length === 0
      ? `${source} から ${fileName} を作りました。保存するときは保存先を選んでください`
      : `${source} から ${fileName} を作りました。解決できなかった名前が ${unresolved.length} 件あります: ${unresolved.join(', ')}`,
  helpTitle: 'NodeWeaver ヘルプ',
  helpIntro:
    'NodeWeaver は OPC UA の情報モデル（NodeSet2.xml）を設計・編集するアプリです。まずはサンプル NodeSet を開いて試してみてください。',
  helpSections: [
    {
      heading: 'はじめに',
      items: [
        'ウインドウ上部のメニューと Mac のメニューバーには同じ操作があります。「ファイル」メニューの「NodeSet を開く…」で NodeSet2.xml を開くか、「新規作成…」で名前空間 URI を決めて空の NodeSet を作ります。「最近使ったファイルを開く」に、最近開いた・保存したファイルが並びます。',
        'ヘルプメニューの「サンプル NodeSet を開く」で、小さなボイラープラントのモデルを開けます。保存するときは保存先を選びます。',
        '「保存」（⌘S）で変更を書き戻し、「別名で保存…」（⇧⌘S）で別のファイルに書き出します。',
      ],
    },
    {
      heading: 'ツリーと検索',
      items: [
        '左のツリーは、階層参照に沿ったノードの一覧です。▸ で開閉し、名前をクリックして選びます。',
        '⌘ クリックで選択に加えたり外したりし、Shift クリックで範囲を選びます。',
        '検索欄（⌘F）に BrowseName・DisplayName・NodeId の一部を入れるとツリーを絞り込みます。Enter で最初の一致を選びます。',
        '↑ ↓ で前後のノード、→ で開くか最初の子、← で閉じるか親へ移ります。',
      ],
    },
    {
      heading: 'ノードの編集',
      items: [
        '「属性」タブで、DisplayName などの属性、Variable の DataType・ValueRank・Value、Object の EventNotifier、Method の Executable と引数、DataType の定義を編集します。「そのほかの属性」では、SymbolicName・ReleaseStatus（Draft・Deprecated）・Category・Documentation と、DisplayName・Description の翻訳（2 つ目以降のロケール）を編集します。「アクセスと権限」では、WriteMask・UserWriteMask・AccessRestrictions・RolePermissions と、Variable の MinimumSamplingInterval を編集します。',
        '型の下のインスタンス宣言では ModellingRule（Mandatory・Optional・Placeholder）を選べます。型では IsAbstract を、参照型ではさらに Symmetric と InverseName を編集します。',
        'アナログ値（AnalogItemType など）では、EngineeringUnits を UNECE の単位から検索して選び、EURange・InstrumentRange を設定できます。',
        '「子ノードを追加」で子を作ります。型を選ぶと、インスタンス宣言ごとその型のインスタンスを作ります。作るのは Mandatory な子だけで、Optional な子や Placeholder から作る子は、作ったインスタンスの「型のメンバーを追加」で選んで加えます（Placeholder は、作る子の BrowseName を入れます）。AddIn は、参照型に HasAddIn を、型に AddIn の型を選んで加えます。BrowseName を空にすると、型の既定の名前（DefaultInstanceBrowseName）になります。型が実装する Interface の Mandatory な子も作ります（型に Interface を実装させるには、型に HasInterface の参照を加えます）。',
        'ツリーの下のフォームで、型や Objects の下のオブジェクトなど最上位のノードを追加します。型を追加するときは「上位の型」に継承元を指定できます（参照用 NodeSet の型や、i=2041 のような標準の型の NodeId も使えます）。型の詳細の「上位の型」で、あとから継承元を変えられます。',
        '「参照を追加」で参照を加え、参照の一覧の「削除」で取り除きます。',
        'イベントとアラームでは、イベントを通知する Object から HasNotifier・HasEventSource を張り（その Object の EventNotifier に SubscribeToEvents が立ちます）、型や Method から EventType（上位の型が BaseEventType（i=2041）の ObjectType）へ GeneratesEvent・AlwaysGeneratesEvent を、アラームやその型へ HasCondition を張ります。',
        '「NodeId の変更」でノードの NodeId を変えると、そのノードを指すものも書き換わります。「子孫ごと番号を振り直す」で、選んだノードと子孫に指定した NodeId から番号を振ります。',
        '「グラフ」タブで、選んだノードの参照関係を図で見られます。',
      ],
    },
    {
      heading: '移動・コピー・削除',
      items: [
        'ノードをドラッグして別のノードの上で離すと、子孫ごとその下へ移ります。',
        '⌘C で選んだノードをコピーし、⌘V で選んだノードの下（何も選んでいなければ最上位）に貼り付けます。別の NodeSet を開いてから貼り付けることもできます。',
        '⌘D で複製し、Delete で確認してから削除します。どの操作も ⌘Z で取り消せます。',
      ],
    },
    {
      heading: '型とほかの NodeSet',
      items: [
        '「モデル」メニューの「参照 NodeSet…」で DI など RequiredModel の NodeSet を読み込むと、その型を使ったり、それに照らして検証したりできます。読み込んだものは次の起動時にも読み込みます。「UA Cloud Library で探す…」では、OPC Foundation が公開している NodeSet を、UA Cloud Library の API キーを使って探し、参照用に読み込んだりノードを取り込んだりできます。「検証の設定…」では、実行する検証の項目と、問題をエラー・警告のどちらにするかを選べます。',
        'ツリーの上の「型階層」タブで、NodeSet の型を上位の型の下に並べて表示します。型の詳細には、上位の型や Interface から継承した子ノードと、その継承元を表示します。上位の型が FiniteStateMachineType（i=2771）の ObjectType には「ステートマシン」の欄が出て、State と Transition を一覧し、追加できます（StateType・InitialStateType の Object と StateNumber、TransitionType の Object と TransitionNumber、FromState・ToState の参照を作ります）。「参照用 NodeSet の型も表示」にチェックを入れると、同梱の基本 NodeSet と読み込んだ参照用 NodeSet の型も木に並び、選ぶとその属性とメンバーを表示します（閲覧のみ）。',
        '「モデル」メニューの「ネットワーク図を開く」で、NodeSet と参照用 NodeSet のノードをネットワーク図で表示する別ウインドウを開きます。＋n の付いたノードをクリックすると、子ノードを表示・非表示にできます。右のパネルには選んだノードの属性と参照の一覧が出て、参照をクリックすると相手のノードを表示します。検索欄では名前や NodeId でノードを探して、図に表示できます。ノードはドラッグで動かせ、「並べ直す」で配置し直せます。「PNG を書き出す…」で、表示しているノードを画像として保存できます。編集した内容は、ウインドウを前面に出したときに反映されます。',
        '「ファイル」メニューの「取り込み…」で、別の NodeSet のノードを子孫ごと取り込みます。',
        '「書き出し…」でノードの一覧を CSV・Markdown の表に、選んだノードと依存するノードを新しい NodeSet2 XML に、その DataType を XML Schema・JSON Schema に、ノードを UA-ModelCompiler の ModelDesign XML に、DataType を open62541 などが使う型辞書（.bsd）に書き出し（Draft・Deprecated のノードは除くこともできます）、「CSV から追加…」で CSV の行からノードをまとめて作ります（ObjectType も、その Property・Variable・Method ごと作れます）。',
        '「ModelDesign を開く…」で、UA-ModelCompiler の ModelDesign XML から新しい NodeSet を作ります。インスタンスには型の Mandatory な子を補い、解決できなかった名前はステータスバーに表示します。',
        '「比較…」で、開いている NodeSet と別のファイルの違いを一覧します。',
        '「モデル」メニューの「モデル情報…」で、名前空間 URI とモデル表を編集します。',
        '「NodeId 一覧 CSV を書き出す…」は数値の NodeId を UA-ModelCompiler 形式の CSV（SymbolicName・番号・NodeClass）に書き出し、「NodeId 一覧 CSV に合わせる…」はその CSV に合わせて NodeId を変えます（以前のリリースの NodeId を引き継ぐときなど）。',
      ],
    },
    {
      heading: '検証',
      items: [
        '編集のたびにモデルを検証し、問題を画面の下に一覧します。項目をクリックすると、そのノードを選びます。',
      ],
    },
  ],
  helpShortcutsTitle: 'キーボードショートカット',
  helpShortcutKeys: 'キー',
  helpShortcutAction: '操作',
  helpShortcuts: [
    { keys: '⌘S', action: '保存' },
    { keys: '⇧⌘S', action: '別名で保存' },
    { keys: '⌘Z', action: '取り消す' },
    { keys: '⇧⌘Z', action: 'やり直す' },
    { keys: '⌘C', action: '選んだノードをコピー' },
    { keys: '⌘V', action: '選んだノードの下に貼り付け' },
    { keys: '⌘D', action: '選んだノードを複製' },
    { keys: 'Delete / ⌫', action: '選んだノードを削除' },
    { keys: '⌘F', action: 'ノードを検索' },
    { keys: '↑ ↓', action: '前・次のノード' },
    { keys: '→ ←', action: '開く・閉じる、子へ・親へ' },
    { keys: 'Home / End', action: '最初・最後のノード' },
    { keys: '⇧⌘/', action: 'ヘルプメニューを開く（「NodeWeaver ヘルプ」を選ぶ）' },
  ],
  deleteDialog: (label) => ({
    title: 'ノードの削除',
    message: `「${label}」を削除しますか？このノードへの参照も削除されます。`,
    okLabel: '削除',
    cancelLabel: 'キャンセル',
  }),
  deleteNodesDialog: (count) => ({
    title: 'ノードの削除',
    message: `${count} 件のノードを削除しますか？これらのノードへの参照も削除されます。`,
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
