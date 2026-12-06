import { useId, useState, type FormEvent } from 'react';
import type { NodeClass, UANode } from '../types/nodeset';
import { hasQualifiedName } from './format';
import { TypeDefinitionSelect } from './TypeDefinitionSelect';
import { useI18n } from '../i18n/I18nProvider';

export interface NewTopLevelNode {
  nodeClass: NodeClass;
  browseName: string;
  /** インスタンス化する型の NodeId（省略時は既定の TypeDefinition） */
  typeDefinition?: string;
}

interface AddTopLevelNodeFormProps {
  /** BrowseName の初期値にする名前空間プレフィックス（例: "1:"） */
  namespacePrefix: string;
  /** NodeSet のノード（インスタンス化できる型を TypeDefinition の候補にする） */
  types?: UANode[];
  onAdd: (node: NewTopLevelNode) => void;
}

/** 最上位に置けるノードクラス（Method は親が必要なため除く） */
const TOP_LEVEL_CLASSES: NodeClass[] = [
  'Object',
  'Variable',
  'ObjectType',
  'VariableType',
  'DataType',
  'ReferenceType',
];

/** NodeSet の最上位にノードを追加するフォーム。追加後は親が key で作り直す */
export function AddTopLevelNodeForm({
  namespacePrefix,
  types = [],
  onAdd,
}: AddTopLevelNodeFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [nodeClass, setNodeClass] = useState<NodeClass>('Object');
  const [browseName, setBrowseName] = useState(namespacePrefix);
  const [typeDefinition, setTypeDefinition] = useState('');
  const canAdd = hasQualifiedName(browseName);

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (canAdd) {
      onAdd({
        nodeClass,
        browseName: browseName.trim(),
        ...(typeDefinition && { typeDefinition }),
      });
    }
  };

  return (
    <form className="add-top-level" onSubmit={handleSubmit} aria-labelledby={`${id}-heading`}>
      <h3 id={`${id}-heading`}>{t.addNode}</h3>
      <label htmlFor={`${id}-class`}>NodeClass</label>
      <select
        id={`${id}-class`}
        value={nodeClass}
        onChange={(e) => {
          setNodeClass(e.target.value as NodeClass);
          setTypeDefinition('');
        }}
      >
        {TOP_LEVEL_CLASSES.map((value) => (
          <option key={value}>{value}</option>
        ))}
      </select>
      <TypeDefinitionSelect
        id={`${id}-type`}
        nodeClass={nodeClass}
        types={types}
        value={typeDefinition}
        onChange={setTypeDefinition}
      />
      <label htmlFor={`${id}-name`}>BrowseName</label>
      <input id={`${id}-name`} value={browseName} onChange={(e) => setBrowseName(e.target.value)} />
      <button type="submit" disabled={!canAdd}>
        {t.addNode}
      </button>
    </form>
  );
}
