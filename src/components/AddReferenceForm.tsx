import { useId, useState, type FormEvent } from 'react';
import type { Reference, UANode } from '../types/nodeset';
import { nodeLabel } from './format';
import { useI18n } from '../i18n/I18nProvider';

interface AddReferenceFormProps {
  /** 参照を記録するノード */
  node: UANode;
  /** NodeSet のノードと参照用 NodeSet の型（参照先の候補と、独自の参照型の一覧に使う） */
  nodes: UANode[];
  onAdd: (reference: Reference) => void;
}

/** 標準の参照型（ns=0）。NodeSet が定義する ReferenceType ノードはこの後ろに並べる */
const STANDARD_REFERENCE_TYPES = [
  'HasComponent',
  'HasProperty',
  'Organizes',
  'HasOrderedComponent',
  'HasSubtype',
  'HasTypeDefinition',
  'HasModellingRule',
  'HasEventSource',
  'HasNotifier',
  'GeneratesEvent',
  'HasEncoding',
];

type Direction = 'forward' | 'inverse';

/** 選択ノードに参照を追加するフォーム。追加後は親が key で作り直す */
export function AddReferenceForm({ node, nodes, onAdd }: AddReferenceFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [referenceType, setReferenceType] = useState(STANDARD_REFERENCE_TYPES[0]);
  const [direction, setDirection] = useState<Direction>('forward');
  const [target, setTarget] = useState('');

  const customReferenceTypes = nodes.filter((n) => n.nodeClass === 'ReferenceType');
  const candidates = nodes.filter((n) => n.nodeId !== node.nodeId);
  const canAdd = target.trim() !== '';

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (!canAdd) {
      return;
    }
    onAdd({ referenceType, isForward: direction === 'forward', target: target.trim() });
  };

  return (
    <form className="add-reference" onSubmit={handleSubmit} aria-labelledby={`${id}-heading`}>
      <h3 id={`${id}-heading`}>{t.addReference}</h3>
      <label htmlFor={`${id}-type`}>ReferenceType</label>
      <select
        id={`${id}-type`}
        value={referenceType}
        onChange={(e) => setReferenceType(e.target.value)}
      >
        {STANDARD_REFERENCE_TYPES.map((type) => (
          <option key={type}>{type}</option>
        ))}
        {customReferenceTypes.map((type, i) => (
          <option key={`${i}:${type.nodeId}`} value={type.nodeId}>
            {`${nodeLabel(type)} (${type.nodeId})`}
          </option>
        ))}
      </select>
      <label htmlFor={`${id}-direction`}>{t.direction}</label>
      <select
        id={`${id}-direction`}
        value={direction}
        onChange={(e) => setDirection(e.target.value as Direction)}
      >
        <option value="forward">{t.forward}</option>
        <option value="inverse">{t.inverse}</option>
      </select>
      <label htmlFor={`${id}-target`}>{t.target}</label>
      <input
        id={`${id}-target`}
        list={`${id}-candidates`}
        value={target}
        placeholder="ns=1;i=1001"
        onChange={(e) => setTarget(e.target.value)}
      />
      <datalist id={`${id}-candidates`}>
        {candidates.map((candidate, i) => (
          <option
            key={`${i}:${candidate.nodeId}`}
            value={candidate.nodeId}
            label={nodeLabel(candidate)}
          />
        ))}
      </datalist>
      <button type="submit" disabled={!canAdd}>
        {t.addReference}
      </button>
    </form>
  );
}
