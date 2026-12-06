import { useId, useState, type FormEvent } from 'react';
import type { LocalizedText, NodeClass, UANode } from '../types/nodeset';
import { hasQualifiedName, namespacePrefix, nodeLabel } from './format';
import { TypeDefinitionSelect } from './TypeDefinitionSelect';
import { useI18n } from '../i18n/I18nProvider';

export interface NodeAttributesUpdate {
  browseName: string;
  displayName: LocalizedText;
  description?: LocalizedText;
}

export interface NewChild {
  nodeClass: NodeClass;
  browseName: string;
  referenceType: string;
  /** インスタンス化する型の NodeId（省略時は既定の TypeDefinition） */
  typeDefinition?: string;
}

/** 移動先（新しい親の NodeId と、親 → 子の参照型） */
export interface NewParent {
  parent: string;
  referenceType: string;
}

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
}

/** 移動できるノードクラス（ParentNodeId を持つインスタンス） */
const MOVABLE_CLASSES: NodeClass[] = ['Object', 'Variable', 'Method'];

/** 子を持てるノードクラス（移動先の親の候補） */
const PARENT_CLASSES: NodeClass[] = ['Object', 'Variable', 'ObjectType', 'VariableType'];

/** NodeSet 外の移動先の候補（標準の Objects フォルダ） */
const OBJECTS_FOLDER = { nodeId: 'i=85', label: 'Objects' };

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
  'HasSubtype',
];

/** インスタンスの親子関係の参照型（移動に使う） */
const MOVE_REFERENCE_TYPES = CHILD_REFERENCE_TYPES.filter((type) => type !== 'HasSubtype');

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

  const [newParent, setNewParent] = useState('');
  const [moveReferenceType, setMoveReferenceType] = useState(MOVE_REFERENCE_TYPES[0]);
  const canMove = newParent.trim() !== '';
  const parents = parentCandidates.filter(
    (candidate) => candidate.nodeId !== node.nodeId && PARENT_CLASSES.includes(candidate.nodeClass),
  );

  const canSave = hasQualifiedName(browseName);
  const canAdd = hasQualifiedName(childName);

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
      browseName: childName.trim(),
      referenceType,
      ...(typeDefinition && { typeDefinition }),
    });
    setChildName(prefix);
    setTypeDefinition('');
  };

  const handleMove = (event: FormEvent) => {
    event.preventDefault();
    if (canMove) {
      onMove({ parent: newParent.trim(), referenceType: moveReferenceType });
    }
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

      {MOVABLE_CLASSES.includes(node.nodeClass) && (
        <form onSubmit={handleMove} aria-labelledby={`${id}-move`}>
          <h3 id={`${id}-move`}>{t.moveNode}</h3>
          <label htmlFor={`${id}-parent`}>{t.newParent}</label>
          <input
            id={`${id}-parent`}
            list={`${id}-parents`}
            value={newParent}
            placeholder="ns=1;i=1001"
            onChange={(e) => setNewParent(e.target.value)}
          />
          <datalist id={`${id}-parents`}>
            <option value={OBJECTS_FOLDER.nodeId} label={OBJECTS_FOLDER.label} />
            {parents.map((candidate, i) => (
              <option
                key={`${i}:${candidate.nodeId}`}
                value={candidate.nodeId}
                label={nodeLabel(candidate)}
              />
            ))}
          </datalist>
          <label htmlFor={`${id}-move-reference`}>ReferenceType</label>
          <select
            id={`${id}-move-reference`}
            value={moveReferenceType}
            onChange={(e) => setMoveReferenceType(e.target.value)}
          >
            {MOVE_REFERENCE_TYPES.map((type) => (
              <option key={type}>{type}</option>
            ))}
          </select>
          <button type="submit" disabled={!canMove}>
            {t.move}
          </button>
        </form>
      )}

      <div className="node-buttons">
        <button type="button" onClick={onDuplicate}>
          {t.duplicateNode}
        </button>
        <button type="button" className="danger" onClick={onDelete}>
          {t.deleteNode}
        </button>
      </div>
    </div>
  );
}
