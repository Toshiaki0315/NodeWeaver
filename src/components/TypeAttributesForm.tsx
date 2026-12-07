import { useId, useState, type FormEvent } from 'react';
import type { ModellingRule, TypeAttributesUpdate, UANode } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

const MODELLING_RULES: ModellingRule[] = [
  'Mandatory',
  'Optional',
  'MandatoryPlaceholder',
  'OptionalPlaceholder',
];

interface ModellingRuleFormProps {
  /** 今の ModellingRule（無ければ null） */
  rule: ModellingRule | null;
  onUpdate: (rule: ModellingRule | null) => void;
}

/** インスタンス宣言の ModellingRule を選ぶ。ノードや内容が変わったら親が key で作り直す */
export function ModellingRuleForm({ rule, onUpdate }: ModellingRuleFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [selected, setSelected] = useState<ModellingRule | ''>(rule ?? '');
  const changed = selected !== (rule ?? '');

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (changed) {
      onUpdate(selected || null);
    }
  };

  return (
    <form className="variable-attributes modelling-rule" onSubmit={handleSubmit}>
      <label htmlFor={`${id}-rule`}>ModellingRule</label>
      <select
        id={`${id}-rule`}
        value={selected}
        onChange={(e) => setSelected(e.target.value as ModellingRule | '')}
      >
        <option value="">{t.noModellingRule}</option>
        {MODELLING_RULES.map((option) => (
          <option key={option} value={option}>
            {option}
          </option>
        ))}
      </select>
      <button type="submit" disabled={!changed}>
        {t.apply}
      </button>
    </form>
  );
}

interface TypeAttributesFormProps {
  node: UANode;
  onUpdate: (update: TypeAttributesUpdate) => void;
}

/** 型の IsAbstract と、ReferenceType の Symmetric・InverseName を編集する（型でなければ何も表示しない） */
export function TypeAttributesForm({ node, onUpdate }: TypeAttributesFormProps) {
  const id = useId();
  const { t } = useI18n();
  const isType =
    node.nodeClass === 'ObjectType' ||
    node.nodeClass === 'VariableType' ||
    node.nodeClass === 'DataType' ||
    node.nodeClass === 'ReferenceType';
  const referenceType = node.nodeClass === 'ReferenceType' ? node : null;
  const [isAbstract, setIsAbstract] = useState(isType && node.isAbstract);
  const [symmetric, setSymmetric] = useState(referenceType?.symmetric ?? false);
  const [inverseName, setInverseName] = useState(referenceType?.inverseName?.text ?? '');
  if (!isType) {
    return null;
  }

  const trimmedInverse = symmetric ? '' : inverseName.trim();
  const changed =
    isAbstract !== node.isAbstract ||
    (referenceType !== null &&
      (symmetric !== referenceType.symmetric ||
        trimmedInverse !== (referenceType.inverseName?.text ?? '')));

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (!changed) {
      return;
    }
    if (!referenceType) {
      onUpdate({ isAbstract });
      return;
    }
    const locale = referenceType.inverseName?.locale;
    onUpdate({
      isAbstract,
      symmetric,
      ...(trimmedInverse && {
        inverseName: locale ? { locale, text: trimmedInverse } : { text: trimmedInverse },
      }),
    });
  };

  return (
    <form className="variable-attributes type-attributes" onSubmit={handleSubmit} aria-labelledby={`${id}-heading`}>
      <h3 id={`${id}-heading`}>{t.typeAttributes}</h3>
      <label className="checkbox">
        <input
          type="checkbox"
          checked={isAbstract}
          onChange={(e) => setIsAbstract(e.target.checked)}
        />
        IsAbstract
      </label>
      {referenceType && (
        <>
          <label className="checkbox">
            <input
              type="checkbox"
              checked={symmetric}
              onChange={(e) => setSymmetric(e.target.checked)}
            />
            Symmetric
          </label>
          <label htmlFor={`${id}-inverse`}>InverseName</label>
          <input
            id={`${id}-inverse`}
            value={symmetric ? '' : inverseName}
            disabled={symmetric}
            onChange={(e) => setInverseName(e.target.value)}
          />
        </>
      )}
      <button type="submit" disabled={!changed}>
        {t.apply}
      </button>
    </form>
  );
}
