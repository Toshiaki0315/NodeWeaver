import { useId, useState, type FormEvent } from 'react';
import type { LocalizedText, NodeClass, UANode } from '../types/nodeset';
import { hasQualifiedName, namespacePrefix } from './format';
import { MOVABLE_CLASSES, MoveNodeForm, type NewParent } from './MoveNodeForm';
import { ChangeNodeIdForm, RenumberForm } from './NodeIdForms';
import { TypeDefinitionSelect } from './TypeDefinitionSelect';
import { useI18n } from '../i18n/I18nProvider';

export interface NodeAttributesUpdate {
  browseName: string;
  displayName: LocalizedText;
  description?: LocalizedText;
}

export interface NewChild {
  nodeClass: NodeClass;
  /** 型を選んだときは省略でき、型の既定の名前（DefaultInstanceBrowseName）になる */
  browseName?: string;
  referenceType: string;
  /** インスタンス化する型の NodeId（省略時は既定の TypeDefinition） */
  typeDefinition?: string;
}

export type { NewParent };

interface NodeActionsProps {
  node: UANode;
  /** NodeSet のノード（インスタンス化できる型を子の TypeDefinition の候補にする） */
  types?: UANode[];
  /** NodeSet のノード（移動先の親の候補にする） */
  parentCandidates?: UANode[];
  onUpdate: (update: NodeAttributesUpdate) => void;
  onAddChild: (child: NewChild) => void;
  onDelete: () => void;
  onDuplicate: () => void;
  onMove: (parent: NewParent) => void;
  onChangeNodeId: (newNodeId: string) => void;
  /** ノードを子孫ごと、`first` から順に番号を振り直す */
  onRenumber: (first: string) => void;
}

const NODE_CLASSES: NodeClass[] = [
  'Object',
  'Variable',
  'Method',
  'ObjectType',
  'VariableType',
  'DataType',
  'ReferenceType',
];

const CHILD_REFERENCE_TYPES = [
  'HasComponent',
  'HasProperty',
  'Organizes',
  'HasOrderedComponent',
  'HasAddIn',
  'HasSubtype',
];

/** 選択ノードの編集・子ノード追加・移動・複製・削除。ノードや内容が変わったら親が key で作り直す。 */
export function NodeActions({
  node,
  types = [],
  parentCandidates = [],
  onUpdate,
  onAddChild,
  onDelete,
  onDuplicate,
  onMove,
  onChangeNodeId,
  onRenumber,
}: NodeActionsProps) {
  const id = useId();
  const { t } = useI18n();
  const prefix = namespacePrefix(node.browseName);

  const [browseName, setBrowseName] = useState(node.browseName);
  const [displayName, setDisplayName] = useState(node.displayName.text);
  const [locale, setLocale] = useState(node.displayName.locale ?? '');
  const [description, setDescription] = useState(node.description?.text ?? '');

  const [childName, setChildName] = useState(prefix);
  const [childClass, setChildClass] = useState<NodeClass>('Variable');
  const [referenceType, setReferenceType] = useState(CHILD_REFERENCE_TYPES[0]);
  const [typeDefinition, setTypeDefinition] = useState('');

  const canSave = hasQualifiedName(browseName);
  const namedChild = hasQualifiedName(childName);
  const canAdd = namedChild || typeDefinition !== '';

  const handleSave = (event: FormEvent) => {
    event.preventDefault();
    if (!canSave) {
      return;
    }
    const trimmedLocale = locale.trim();
    const trimmedDescription = description.trim();
    const descriptionLocale = node.description?.locale;
    onUpdate({
      browseName: browseName.trim(),
      displayName: trimmedLocale
        ? { text: displayName, locale: trimmedLocale }
        : { text: displayName },
      ...(trimmedDescription && {
        description: descriptionLocale
          ? { locale: descriptionLocale, text: trimmedDescription }
          : { text: trimmedDescription },
      }),
    });
  };

  const handleAdd = (event: FormEvent) => {
    event.preventDefault();
    if (!canAdd) {
      return;
    }
    onAddChild({
      nodeClass: childClass,
      ...(namedChild && { browseName: childName.trim() }),
      referenceType,
      ...(typeDefinition && { typeDefinition }),
    });
    setChildName(prefix);
    setTypeDefinition('');
  };

  return (
    <div className="node-actions">
      <form onSubmit={handleSave} aria-labelledby={`${id}-edit`}>
        <h3 id={`${id}-edit`}>{t.editAttributes}</h3>
        <label htmlFor={`${id}-browse`}>BrowseName</label>
        <input
          id={`${id}-browse`}
          value={browseName}
          onChange={(e) => setBrowseName(e.target.value)}
        />
        <label htmlFor={`${id}-display`}>DisplayName</label>
        <input
          id={`${id}-display`}
          value={displayName}
          onChange={(e) => setDisplayName(e.target.value)}
        />
        <label htmlFor={`${id}-locale`}>{t.locale}</label>
        <input id={`${id}-locale`} value={locale} onChange={(e) => setLocale(e.target.value)} />
        <label htmlFor={`${id}-description`}>Description</label>
        <textarea
          id={`${id}-description`}
          value={description}
          onChange={(e) => setDescription(e.target.value)}
        />
        <button type="submit" disabled={!canSave}>
          {t.apply}
        </button>
      </form>

      <form onSubmit={handleAdd} aria-labelledby={`${id}-add`}>
        <h3 id={`${id}-add`}>{t.addChild}</h3>
        <label htmlFor={`${id}-class`}>NodeClass</label>
        <select
          id={`${id}-class`}
          value={childClass}
          onChange={(e) => {
            setChildClass(e.target.value as NodeClass);
            setTypeDefinition('');
          }}
        >
          {NODE_CLASSES.map((nodeClass) => (
            <option key={nodeClass}>{nodeClass}</option>
          ))}
        </select>
        <TypeDefinitionSelect
          id={`${id}-type`}
          nodeClass={childClass}
          types={types}
          value={typeDefinition}
          onChange={setTypeDefinition}
        />
        <label htmlFor={`${id}-child`}>{t.childBrowseName}</label>
        <input
          id={`${id}-child`}
          value={childName}
          placeholder={typeDefinition ? t.defaultInstanceName : undefined}
          onChange={(e) => setChildName(e.target.value)}
        />
        <label htmlFor={`${id}-reference`}>ReferenceType</label>
        <select
          id={`${id}-reference`}
          value={referenceType}
          onChange={(e) => setReferenceType(e.target.value)}
        >
          {CHILD_REFERENCE_TYPES.map((type) => (
            <option key={type}>{type}</option>
          ))}
        </select>
        <button type="submit" disabled={!canAdd}>
          {t.addChild}
        </button>
      </form>

      <ChangeNodeIdForm nodeId={node.nodeId} onChange={onChangeNodeId} />
      <RenumberForm count={1} onRenumber={onRenumber} />

      {MOVABLE_CLASSES.includes(node.nodeClass) && (
        <MoveNodeForm
          title={t.moveNode}
          parentCandidates={parentCandidates}
          movingIds={[node.nodeId]}
          onMove={onMove}
        />
      )}

      <div className="node-buttons">
        <button type="button" title="⌘D" aria-keyshortcuts="Meta+D" onClick={onDuplicate}>
          {t.duplicateNode}
        </button>
        <button
          type="button"
          className="danger"
          title="⌫"
          aria-keyshortcuts="Delete"
          onClick={onDelete}
        >
          {t.deleteNode}
        </button>
      </div>
    </div>
  );
}
