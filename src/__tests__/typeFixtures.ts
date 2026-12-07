import type { ReferenceView, UANode } from '../types/nodeset';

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

/** 参照用に読み込んだ DI の型（編集中の NodeSet では DI が ns=2） */
export const deviceType: UANode = {
  nodeClass: 'ObjectType',
  nodeId: 'ns=2;i=1002',
  browseName: '2:DeviceType',
  displayName: { text: 'DeviceType' },
  references: [],
  isAbstract: false,
};

export const deviceHealthEnumeration: UANode = {
  nodeClass: 'DataType',
  nodeId: 'ns=2;i=6244',
  browseName: '2:DeviceHealthEnumeration',
  displayName: { text: 'DeviceHealthEnumeration' },
  references: [],
  isAbstract: false,
};

export const connectsTo: UANode = {
  nodeClass: 'ReferenceType',
  nodeId: 'ns=2;i=6031',
  browseName: '2:ConnectsTo',
  displayName: { text: 'ConnectsTo' },
  references: [],
  isAbstract: false,
  symmetric: false,
};

export const DI_URI = 'http://opcfoundation.org/UA/DI/';

export const diReferences: ReferenceView = {
  nodesets: [
    { name: 'Opc.Ua.Di.NodeSet2.xml', namespaceUri: DI_URI, typeCount: 3, available: true },
    {
      name: 'Opc.Ua.Machinery.NodeSet2.xml',
      namespaceUri: 'http://opcfoundation.org/UA/Machinery/',
      typeCount: 40,
      available: false,
    },
  ],
  nodes: [deviceType, deviceHealthEnumeration, connectsTo],
  missingModels: [],
};
