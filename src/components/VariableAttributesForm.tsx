import { useId, useState, type FormEvent } from 'react';
import type {
  FieldValue,
  UANode,
  ValueEdit,
  ValueView,
  VariableNode,
  VariableUpdate,
} from '../types/nodeset';
import { ACCESS_LEVEL_BITS } from './format';
import { DataTypeOptions, ValueRankOptions } from './rowEditing';
import { ValueItemsEditor } from './ValueItemsEditor';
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
  // 配列・Structure の値（null は値なし）
  const initialItems = view?.kind === 'array' ? (view.items ?? null) : null;
  const [items, setItems] = useState<string[] | null>(initialItems);
  const initialFields = view?.kind === 'structure' ? (view.values ?? null) : null;
  const [fields, setFields] = useState<FieldValue[] | null>(initialFields);

  // 配列・Structure は保存済みの DataType・ValueRank の形で編集する（変えたら先に適用してもらう）
  const typeChanged = dataType.trim() !== node.dataType || valueRank !== node.valueRank;
  // 扱えない値（多次元配列・構造体の配列など）は XML のまま表示し、変更しない
  const valueEditable = node.value === undefined || view?.kind === 'scalar';
  const canApply = dataType.trim() !== '';
  const valueEdit = (): ValueEdit => {
    if (view?.kind === 'array') {
      if (typeChanged || sameValue(items, initialItems)) {
        return { kind: 'keep' };
      }
      return items === null ? { kind: 'clear' } : { kind: 'array', items };
    }
    if (view?.kind === 'structure') {
      if (typeChanged || sameValue(fields, initialFields)) {
        return { kind: 'keep' };
      }
      return fields === null ? { kind: 'clear' } : { kind: 'structure', fields };
    }
    if (!valueEditable || value === initialValue) {
      return { kind: 'keep' };
    }
    return value === '' ? { kind: 'clear' } : { kind: 'scalar', text: value };
  };

  /** 値を設定する・しないを切り替える（設定するときは空の値から始める） */
  const toggleValue = (on: boolean) => {
    if (view?.kind === 'array') {
      setItems(on ? [] : null);
    } else if (view?.kind === 'structure') {
      setFields(
        on
          ? view.fields.map(({ name, isArray }) =>
              isArray ? { name, items: [] } : { name, text: '' },
            )
          : null,
      );
    }
  };
  const replaceField = (index: number, field: FieldValue) =>
    setFields((current) => current && current.map((f, i) => (i === index ? field : f)));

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
      {view?.kind === 'array' || view?.kind === 'structure' ? (
        <>
          <span className="field-caption">Value</span>
          <div className="structured-value">
            <label className="checkbox">
              <input
                type="checkbox"
                checked={(view.kind === 'array' ? items : fields) !== null}
                disabled={typeChanged}
                onChange={(e) => toggleValue(e.target.checked)}
              />
              {t.setValue}
            </label>
            {typeChanged ? (
              <p className="hint">{t.applyTypeFirst}</p>
            ) : view.kind === 'array' ? (
              items && (
                <ValueItemsEditor
                  legend={`Value (${view.typeName}[])`}
                  items={items}
                  onChange={setItems}
                />
              )
            ) : (
              fields && (
                <div className="structure-fields">
                  {view.fields.map((field, index) =>
                    field.isArray ? (
                      <ValueItemsEditor
                        key={field.name}
                        legend={`${field.name} (${field.typeName}[])`}
                        items={fields[index]?.items ?? []}
                        onChange={(items) => replaceField(index, { name: field.name, items })}
                      />
                    ) : (
                      <div key={field.name} className="structure-field">
                        <label htmlFor={`${id}-field-${index}`}>
                          {`${field.name} (${field.typeName})`}
                        </label>
                        <input
                          id={`${id}-field-${index}`}
                          value={fields[index]?.text ?? ''}
                          onChange={(e) =>
                            replaceField(index, { name: field.name, text: e.target.value })
                          }
                        />
                      </div>
                    ),
                  )}
                </div>
              )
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
            onChange={(e) => onChange(e.target.checked ? value | bit : value & ~bit)}
          />
          {label}
        </label>
      ))}
    </fieldset>
  );
}

/** 配列・Structure の値が同じか */
function sameValue(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}
