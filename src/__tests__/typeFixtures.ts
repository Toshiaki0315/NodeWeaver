import type { UANode } from '../types/nodeset';

/** インスタンス化できる型とできない型（TypeDefinition の候補のテスト用） */
export const boilerType: UANode = {
  nodeClass: 'ObjectType',
  nodeId: 'ns=1;i=3001',
  browseName: '1:BoilerType',
  displayName: { text: 'BoilerType' },
  references: [],
  isAbstract: false,
};

export const abstractType: UANode = {
  nodeClass: 'ObjectType',
  nodeId: 'ns=1;i=3002',
  browseName: '1:AbstractType',
  displayName: { text: 'AbstractType' },
  references: [],
  isAbstract: true,
};

export const rangeType: UANode = {
  nodeClass: 'VariableType',
  nodeId: 'ns=1;i=3003',
  browseName: '1:RangeType',
  displayName: { text: 'RangeType' },
  references: [],
  dataType: 'Double',
  valueRank: -1,
  isAbstract: false,
};

export const types = [boilerType, abstractType, rangeType];
