import type { EditorView, NodeSetOverview, ReferenceGraph } from '../types/nodeset';

/** minimal_nodeset2.xml + 子を持つ 2 階層目を加えた Rust 出力相当のサンプル */
export const sampleOverview: NodeSetOverview = {
  namespaceUris: ['http://example.com/NodeWeaver/Sample'],
  models: [{ modelUri: 'http://example.com/NodeWeaver/Sample', version: '1.0.0' }],
  nodes: [
    {
      nodeClass: 'Object',
      nodeId: 'ns=1;i=1001',
      browseName: '1:SampleDevice',
      displayName: { text: 'SampleDevice' },
      references: [
        { referenceType: 'Organizes', isForward: false, target: 'i=85' },
        { referenceType: 'HasTypeDefinition', isForward: true, target: 'i=58' },
      ],
      eventNotifier: 0,
    },
    {
      nodeClass: 'Variable',
      nodeId: 'ns=1;i=1002',
      browseName: '1:Temperature',
      displayName: { locale: 'en', text: 'Temperature' },
      description: { text: 'Current temperature' },
      references: [
        {
          referenceType: 'HasComponent',
          isForward: false,
          target: 'ns=1;i=1001',
        },
        { referenceType: 'HasTypeDefinition', isForward: true, target: 'i=63' },
      ],
      dataType: 'Double',
      valueRank: -1,
      accessLevel: 3,
      userAccessLevel: 1,
      historizing: false,
      value: '<uax:Double>21.5</uax:Double>',
    },
    {
      nodeClass: 'Variable',
      nodeId: 'ns=1;i=1003',
      browseName: '1:Unit',
      displayName: { text: 'Unit' },
      references: [],
      dataType: 'String',
      valueRank: -1,
      accessLevel: 1,
      userAccessLevel: 1,
      historizing: false,
    },
    {
      nodeClass: 'Method',
      nodeId: 'ns=1;i=2000',
      browseName: '1:Reset',
      displayName: { text: 'Reset' },
      references: [],
      executable: true,
    },
  ],
  tree: [
    {
      index: 0,
      children: [{ index: 1, children: [{ index: 2, children: [] }] }],
    },
    { index: 3, children: [] },
  ],
  issues: [],
  values: [null, { kind: 'scalar', text: '21.5' }, null, null],
  methodArguments: [
    null,
    null,
    null,
    { input: [{ name: 'Delay', dataType: 'i=6', valueRank: -1 }], output: [] },
  ],
  definitionKinds: [null, null, null, null],
  instanceDeclarations: [null, null, null, null],
  analogItems: [null, null, null, null],
  designNotes: [null, null, null, null],
  stateMachines: [null, null, null, null],
};

export const sampleView: EditorView = {
  overview: sampleOverview,
  canUndo: false,
  canRedo: false,
  dirty: false,
  droppedContent: [],
  references: { nodesets: [], nodes: [], missingModels: [] },
};

/** SampleDevice を中心とした参照関係グラフ */
export const sampleGraph: ReferenceGraph = {
  nodes: [
    {
      nodeId: 'ns=1;i=1001',
      label: 'SampleDevice',
      nodeClass: 'Object',
      isCenter: true,
    },
    { nodeId: 'i=85', label: 'Objects', isCenter: false },
    { nodeId: 'i=58', label: 'BaseObjectType', isCenter: false },
    {
      nodeId: 'ns=1;i=1002',
      label: 'Temperature',
      nodeClass: 'Variable',
      isCenter: false,
    },
  ],
  edges: [
    { source: 'i=85', target: 'ns=1;i=1001', referenceType: 'Organizes' },
    {
      source: 'ns=1;i=1001',
      target: 'i=58',
      referenceType: 'HasTypeDefinition',
    },
    {
      source: 'ns=1;i=1001',
      target: 'ns=1;i=1002',
      referenceType: 'HasComponent',
    },
  ],
  omitted: 0,
};
