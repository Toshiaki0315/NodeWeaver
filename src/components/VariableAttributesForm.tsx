import { useId, useState, type FormEvent } from 'react';
import type { UANode, ValueEdit, VariableNode, VariableUpdate } from '../types/nodeset';
import { ACCESS_LEVEL_BITS, BUILT_IN_SCALAR_TYPES, VALUE_RANKS, nodeLabel } from './format';
import { useI18n } from '../i18n/I18nProvider';

interface VariableAttributesFormProps {
  node: VariableNode;
  /** 値が組み込み型のスカラーなら、その文字列表現（それ以外は null） */
  scalarValue: string | null;
  /** NodeSet が定義する DataType ノード（DataType の候補に加える） */
  dataTypes: UANode[];
  onUpdate: (update: VariableUpdate) => void;
}

/** Variable / VariableType の DataType・ValueRank・アクセス属性・値の編集フォーム */
export function VariableAttributesForm({
  node,
  scalarValue,
  dataTypes,
  onUpdate,
}: VariableAttributesFormProps) {
  const id = useId();
  const { t } = useI18n();
  const isVariable = node.nodeClass === 'Variable';
  const [dataType, setDataType] = useState(node.dataType);
  const [valueRank, setValueRank] = useState(node.valueRank);
  const [arrayDimensions, setArrayDimensions] = useState(node.arrayDimensions ?? '');
  const [accessLevel, setAccessLevel] = useState(isVariable ? node.accessLevel : 0);
  const [userAccessLevel, setUserAccessLevel] = useState(isVariable ? node.userAccessLevel : 0);
  const [historizing, setHistorizing] = useState(isVariable && node.historizing);
  const initialValue = scalarValue ?? '';
  const [value, setValue] = useState(initialValue);

  // 組み込み型のスカラー以外の値（配列・構造体など）は XML のまま表示し、変更しない
  const valueEditable = node.value === undefined || scalarValue !== null;
  const canApply = dataType.trim() !== '';
  const valueRanks = VALUE_RANKS.some(([rank]) => rank === node.valueRank)
    ? VALUE_RANKS
    : [...VALUE_RANKS, [node.valueRank, String(node.valueRank)] as [number, string]];

  const valueEdit = (): ValueEdit => {
    if (!valueEditable || value === initialValue) {
      return { kind: 'keep' };
    }
    return value === '' ? { kind: 'clear' } : { kind: 'scalar', text: value };
  };

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (!canApply) {
      return;
    }
    const dimensions = arrayDimensions.trim();
    onUpdate({
      dataType: dataType.trim(),
      valueRank,
      ...(dimensions && { arrayDimensions: dimensions }),
      ...(isVariable && { accessLevel, userAccessLevel, historizing }),
      value: valueEdit(),
    });
  };

  return (
    <form className="variable-attributes" onSubmit={handleSubmit} aria-labelledby={`${id}-heading`}>
      <h3 id={`${id}-heading`}>{t.variableAttributes(node.nodeClass)}</h3>
      <label htmlFor={`${id}-data-type`}>DataType</label>
      <input
        id={`${id}-data-type`}
        list={`${id}-data-types`}
        value={dataType}
        onChange={(e) => setDataType(e.target.value)}
      />
      <datalist id={`${id}-data-types`}>
        {BUILT_IN_SCALAR_TYPES.map((type) => (
          <option key={type} value={type} />
        ))}
        {dataTypes.map((type, i) => (
          <option key={`${i}:${type.nodeId}`} value={type.nodeId} label={nodeLabel(type)} />
        ))}
      </datalist>
      <label htmlFor={`${id}-value-rank`}>ValueRank</label>
      <select
        id={`${id}-value-rank`}
        value={valueRank}
        onChange={(e) => setValueRank(Number(e.target.value))}
      >
        {valueRanks.map(([rank, name]) => (
          <option key={rank} value={rank}>
            {name === String(rank) ? name : `${name} (${rank})`}
          </option>
        ))}
      </select>
      <label htmlFor={`${id}-array-dimensions`}>ArrayDimensions</label>
      <input
        id={`${id}-array-dimensions`}
        value={arrayDimensions}
        placeholder="3,4"
        onChange={(e) => setArrayDimensions(e.target.value)}
      />
      {isVariable && (
        <>
          <AccessLevelField name="AccessLevel" value={accessLevel} onChange={setAccessLevel} />
          <AccessLevelField
            name="UserAccessLevel"
            value={userAccessLevel}
            onChange={setUserAccessLevel}
          />
          <label className="checkbox">
            <input
              type="checkbox"
              checked={historizing}
              onChange={(e) => setHistorizing(e.target.checked)}
            />
            Historizing
          </label>
        </>
      )}
      <label htmlFor={`${id}-value`}>Value</label>
      {valueEditable ? (
        <input id={`${id}-value`} value={value} onChange={(e) => setValue(e.target.value)} />
      ) : (
        <>
          <textarea id={`${id}-value`} value={node.value} readOnly rows={3} />
          <p className="hint">{t.valueNotEditable}</p>
        </>
      )}
      <button type="submit" disabled={!canApply}>
        {t.apply}
      </button>
    </form>
  );
}

/** AccessLevel のビットのチェックボックス。表示しないビットはそのまま残す */
function AccessLevelField({
  name,
  value,
  onChange,
}: {
  name: string;
  value: number;
  onChange: (value: number) => void;
}) {
  return (
    <fieldset>
      <legend>{name}</legend>
      {ACCESS_LEVEL_BITS.map(([bit, label]) => (
        <label key={bit} className="checkbox">
          <input
            type="checkbox"
            checked={(value & bit) !== 0}
            onChange={(e) => onChange(e.target.checked ? value | bit : value & ~bit)}
          />
          {label}
        </label>
      ))}
    </fieldset>
  );
}
