import type { NetworkGraph, NetworkNode } from '../types/network';

/** 参照型が HasTypeDefinition でなければ階層参照 */
export function graph(
  nodeIds: string[],
  edges: [source: string, target: string, referenceType: string][],
  roots: string[] = [],
): NetworkGraph {
  return {
    namespaces: [],
    nodes: nodeIds.map((id) => ({
      id,
      browseName: id,
      displayName: id,
      nodeClass: 'Object',
      own: true,
    })),
    edges: edges.map(([source, target, referenceType]) => ({
      source,
      target,
      referenceType,
      hierarchical: referenceType !== 'HasTypeDefinition',
    })),
    roots,
    unresolved: 0,
  };
}

const UA = 'http://opcfoundation.org/UA/';
const OWN = 'http://example.com/Pump/';

const node = (
  id: string,
  name: string,
  nodeClass: NetworkNode['nodeClass'],
  rest: Partial<NetworkNode> = {},
): NetworkNode => ({ id, browseName: name, displayName: name, nodeClass, own: false, ...rest });

export const ROOT = `${UA}::i=84`;
export const OBJECTS = `${UA}::i=85`;
export const TYPES = `${UA}::i=86`;
export const BASE_OBJECT_TYPE = `${UA}::i=58`;
export const PUMP = `${OWN}::i=1001`;
export const SPEED = `${OWN}::i=1002`;

/** Root の下に Objects と Types、Objects の下に編集中の NodeSet の Pump と Speed がある図 */
export const pumpGraph: NetworkGraph = {
  namespaces: [UA, OWN],
  nodes: [
    node(ROOT, 'Root', 'Object', { nodeId: 'i=84', description: 'The root of the address space.' }),
    node(OBJECTS, 'Objects', 'Object', { nodeId: 'i=85' }),
    node(TYPES, 'Types', 'Object', { nodeId: 'i=86' }),
    node(BASE_OBJECT_TYPE, 'BaseObjectType', 'ObjectType', { nodeId: 'i=58' }),
    node(PUMP, 'Pump', 'Object', { nodeId: 'ns=1;i=1001', own: true }),
    node(SPEED, 'Speed', 'Variable', { nodeId: 'ns=1;i=1002', own: true, browseName: 'SpeedRpm' }),
  ],
  edges: [
    { source: ROOT, target: OBJECTS, referenceType: 'Organizes', hierarchical: true },
    { source: ROOT, target: TYPES, referenceType: 'Organizes', hierarchical: true },
    { source: OBJECTS, target: PUMP, referenceType: 'Organizes', hierarchical: true },
    { source: PUMP, target: SPEED, referenceType: 'HasComponent', hierarchical: true },
    {
      source: PUMP,
      target: BASE_OBJECT_TYPE,
      referenceType: 'HasTypeDefinition',
      hierarchical: false,
    },
  ],
  roots: [ROOT],
  unresolved: 0,
};
