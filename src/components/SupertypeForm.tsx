import { useId, useState, type FormEvent } from 'react';
import type { NodeClass, UANode } from '../types/nodeset';
import { NodeOptions } from './NodeOptions';
import { useI18n } from '../i18n/I18nProvider';

/** 型のノードクラスと、上位の型を選ばないときの標準の基底型（Rust 側 `top_level_parent` と対応） */
export const DEFAULT_SUPERTYPES: Partial<Record<NodeClass, string>> = {
  ObjectType: 'i=58',
  VariableType: 'i=63',
  DataType: 'i=22',
  ReferenceType: 'i=32',
};

/** 型に記録された上位の型（逆方向の HasSubtype の参照先）。無ければ空文字 */
export function currentSupertype(node: UANode): string {
  const reference = node.references.find(
    (r) => !r.isForward && (r.referenceType === 'HasSubtype' || r.referenceType === 'i=45'),
  );
  return reference?.target ?? '';
}

interface SupertypeInputProps {
  id: string;
  nodeClass: NodeClass;
  /** 候補にする型（同じノードクラスのものだけを出す） */
  types: UANode[];
  /** 候補から外す型（その型自身） */
  exclude?: string;
  value: string;
  placeholder?: string;
  onChange: (value: string) => void;
}

/** 上位の型の NodeId の入力欄。候補に無い型（標準の型など）も NodeId で指定できる */
export function SupertypeInput({
  id,
  nodeClass,
  types,
  exclude,
  value,
  placeholder,
  onChange,
}: SupertypeInputProps) {
  const { t } = useI18n();
  const candidates = types.filter((type) => type.nodeClass === nodeClass && type.nodeId !== exclude);
  return (
    <>
      <label htmlFor={id}>{t.supertype}</label>
      <input
        id={id}
        list={`${id}-candidates`}
        value={value}
        placeholder={placeholder}
        onChange={(e) => onChange(e.target.value)}
      />
      <NodeOptions id={`${id}-candidates`} candidates={candidates} query={value} />
    </>
  );
}

interface SupertypeFormProps {
  node: UANode;
  /** NodeSet のノードと参照用 NodeSet の型（上位の型の候補にする） */
  types: UANode[];
  onChange: (supertype: string) => void;
}

/** 型の上位の型を変える（型でなければ何も表示しない）。ノードや内容が変わったら親が key で作り直す */
export function SupertypeForm({ node, types, onChange }: SupertypeFormProps) {
  const id = useId();
  const { t } = useI18n();
  const current = currentSupertype(node);
  const [supertype, setSupertype] = useState(current);
  if (!(node.nodeClass in DEFAULT_SUPERTYPES)) {
    return null;
  }
  const trimmed = supertype.trim();
  const changed = trimmed !== '' && trimmed !== current;

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (changed) {
      onChange(trimmed);
    }
  };

  return (
    <form
      className="variable-attributes supertype"
      onSubmit={handleSubmit}
      aria-labelledby={`${id}-heading`}
    >
      <h3 id={`${id}-heading`}>{t.supertype}</h3>
      <SupertypeInput
        id={`${id}-supertype`}
        nodeClass={node.nodeClass}
        types={types}
        exclude={node.nodeId}
        value={supertype}
        onChange={setSupertype}
      />
      <button type="submit" disabled={!changed}>
        {t.apply}
      </button>
    </form>
  );
}
