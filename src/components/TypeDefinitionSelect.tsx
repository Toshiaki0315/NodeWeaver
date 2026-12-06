import type { NodeClass, UANode } from '../types/nodeset';
import { nodeLabel } from './format';
import { useI18n } from '../i18n/I18nProvider';

/** インスタンスのノードクラスと、そのインスタンスを作れる型のノードクラス */
const TYPE_CLASS: Partial<Record<NodeClass, NodeClass>> = {
  Object: 'ObjectType',
  Variable: 'VariableType',
};

/** `nodeClass` のインスタンスを作れる型（抽象型を除く）。`types` には参照用 NodeSet の型も含めてよい */
export function instantiableTypes(nodeClass: NodeClass, types: UANode[]): UANode[] {
  const typeClass = TYPE_CLASS[nodeClass];
  return types.filter(
    (node) =>
      node.nodeClass === typeClass &&
      (node.nodeClass === 'ObjectType' || node.nodeClass === 'VariableType') &&
      !node.isAbstract,
  );
}

interface TypeDefinitionSelectProps {
  id: string;
  nodeClass: NodeClass;
  types: UANode[];
  /** 選んだ型の NodeId（空文字は既定の TypeDefinition） */
  value: string;
  onChange: (value: string) => void;
}

/** 新しいノードの TypeDefinition の選択。候補の型が無いノードクラスでは何も表示しない */
export function TypeDefinitionSelect({
  id,
  nodeClass,
  types,
  value,
  onChange,
}: TypeDefinitionSelectProps) {
  const { t } = useI18n();
  const candidates = instantiableTypes(nodeClass, types);
  if (candidates.length === 0) {
    return null;
  }
  return (
    <>
      <label htmlFor={id}>TypeDefinition</label>
      <select id={id} value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="">{t.defaultTypeDefinition}</option>
        {candidates.map((type, i) => (
          <option key={`${i}:${type.nodeId}`} value={type.nodeId}>
            {`${nodeLabel(type)} (${type.nodeId})`}
          </option>
        ))}
      </select>
    </>
  );
}
