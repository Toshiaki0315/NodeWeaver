import { useId, useState, type FormEvent } from 'react';
import type { NodeClass, UANode } from '../types/nodeset';
import { nodeLabel } from './format';
import { useI18n } from '../i18n/I18nProvider';

/** 移動先（新しい親の NodeId と、親 → 子の参照型） */
export interface NewParent {
  parent: string;
  referenceType: string;
}

/** 移動できるノードクラス（ParentNodeId を持つインスタンス） */
export const MOVABLE_CLASSES: NodeClass[] = ['Object', 'Variable', 'Method'];

/** 子を持てるノードクラス（移動先の親の候補） */
const PARENT_CLASSES: NodeClass[] = ['Object', 'Variable', 'ObjectType', 'VariableType'];

/** NodeSet 外の移動先の候補（標準の Objects フォルダ） */
const OBJECTS_FOLDER = { nodeId: 'i=85', label: 'Objects' };

/** インスタンスの親子関係の参照型（HasSubtype は使わない） */
const MOVE_REFERENCE_TYPES = ['HasComponent', 'HasProperty', 'Organizes', 'HasOrderedComponent'];

interface MoveNodeFormProps {
  title: string;
  /** NodeSet のノード（移動先の親の候補にする） */
  parentCandidates: UANode[];
  /** 移動するノード（移動先の候補から除く） */
  movingIds: string[];
  onMove: (parent: NewParent) => void;
}

/** ノードを別の親の下へ移すフォーム */
export function MoveNodeForm({ title, parentCandidates, movingIds, onMove }: MoveNodeFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [newParent, setNewParent] = useState('');
  const [referenceType, setReferenceType] = useState(MOVE_REFERENCE_TYPES[0]);
  const canMove = newParent.trim() !== '';
  const parents = parentCandidates.filter(
    (candidate) =>
      !movingIds.includes(candidate.nodeId) && PARENT_CLASSES.includes(candidate.nodeClass),
  );

  const handleMove = (event: FormEvent) => {
    event.preventDefault();
    if (canMove) {
      onMove({ parent: newParent.trim(), referenceType });
    }
  };

  return (
    <form onSubmit={handleMove} aria-labelledby={`${id}-move`}>
      <h3 id={`${id}-move`}>{title}</h3>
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
        value={referenceType}
        onChange={(e) => setReferenceType(e.target.value)}
      >
        {MOVE_REFERENCE_TYPES.map((type) => (
          <option key={type}>{type}</option>
        ))}
      </select>
      <button type="submit" disabled={!canMove}>
        {t.move}
      </button>
    </form>
  );
}
