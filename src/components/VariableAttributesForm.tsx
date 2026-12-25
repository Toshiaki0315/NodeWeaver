import { useId, useState, type FormEvent } from 'react';
import type {
  UANode,
  Value,
  ValueEdit,
  ValueView,
  VariableNode,
  VariableUpdate,
} from '../types/nodeset';
import { ACCESS_LEVEL_BITS } from './format';
import { DataTypeOptions, ValueRankOptions } from './rowEditing';
import { TypedValueEditor } from './TypedValueEditor';
import { startingValue } from './typedValue';
import { useI18n } from '../i18n/I18nProvider';

interface VariableAttributesFormProps {
  node: VariableNode;
  /** 値を編集できる形（扱えない値は null。値がまだ無ければスカラーとして入力する） */
  value: ValueView | null;
  /** NodeSet が定義する DataType ノード（DataType の候補に加える） */
  dataTypes: UANode[];
  onUpdate: (update: VariableUpdate) => void;
}

/** Variable / VariableType の DataType・ValueRank・アクセス属性・値の編集フォーム */
export function VariableAttributesForm({
  node,
  value: view,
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
  const initialValue = view?.kind === 'scalar' ? view.text : '';
  const [value, setValue] = useState(initialValue);
  // DataType の定義に沿った値（null は値なし）
  const initialTyped = view?.kind === 'typed' ? (view.value ?? null) : null;
  const [typed, setTyped] = useState<Value | null>(initialTyped);

  // 型に沿った値は保存済みの DataType・ValueRank の形で編集する（変えたら先に適用してもらう）
  const typeChanged = dataType.trim() !== node.dataType || valueRank !== node.valueRank;
  // 扱えない値（多次元配列・構造体の配列など）は XML のまま表示し、変更しない
  const valueEditable = node.value === undefined || view?.kind === 'scalar';
  const canApply = dataType.trim() !== '';
  const valueEdit = (): ValueEdit => {
    if (view?.kind === 'typed') {
      if (typeChanged || sameValue(typed, initialTyped)) {
        return { kind: 'keep' };
      }
      return typed === null ? { kind: 'clear' } : { kind: 'typed', value: typed };
    }
    if (!valueEditable || value === initialValue) {
      return { kind: 'keep' };
    }
    return value === '' ? { kind: 'clear' } : { kind: 'scalar', text: value };
  };

  /** 値を設定する・しないを切り替える（設定するときは新しい値から始める） */
  const toggleValue = (on: boolean) => {
    if (view?.kind === 'typed') {
      setTyped(
        on ? startingValue(view.layout, view.rank, node.valueRank, node.arrayDimensions) : null,
      );
    }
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
      <DataTypeOptions id={`${id}-data-types`} dataTypes={dataTypes} />
      <label htmlFor={`${id}-value-rank`}>ValueRank</label>
      <select
        id={`${id}-value-rank`}
        value={valueRank}
        onChange={(e) => setValueRank(Number(e.target.value))}
      >
        <ValueRankOptions valueRank={node.valueRank} />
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
      {view?.kind === 'typed' ? (
        <>
          <span className="field-caption">Value</span>
          <div className="structured-value">
            <label className="checkbox">
              <input
                type="checkbox"
                checked={typed !== null}
                disabled={typeChanged}
                onChange={(e) => toggleValue(e.target.checked)}
              />
              {t.setValue}
            </label>
            {typeChanged ? (
              <p className="hint">{t.applyTypeFirst}</p>
            ) : (
              typed && <TypedValueEditor layout={view.layout} value={typed} onChange={setTyped} />
            )}
          </div>
        </>
      ) : (
        <>
          <label htmlFor={`${id}-value`}>Value</label>
          {valueEditable ? (
            <input id={`${id}-value`} value={value} onChange={(e) => setValue(e.target.value)} />
          ) : (
            <>
              <textarea id={`${id}-value`} value={node.value} readOnly rows={3} />
              <p className="hint">{t.valueNotEditable}</p>
            </>
          )}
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
            // ビット演算の結果は符号付きなので、符号なしに戻す
            onChange={(e) => onChange((e.target.checked ? value | bit : value & ~bit) >>> 0)}
          />
          {label}
        </label>
      ))}
    </fieldset>
  );
}

/** 型に沿った値が同じか */
function sameValue(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}
