import { useId, useRef, useState, type FormEvent } from 'react';
import type { DataTypeField, DefinitionKind, UANode } from '../types/nodeset';
import { builtInTypeName } from './format';
import { DataTypeOptions, RowActions, ValueRankOptions, moveItem } from './rowEditing';
import { useI18n } from '../i18n/I18nProvider';

interface DataTypeDefinitionFormProps {
  kind: DefinitionKind;
  /** 今の定義の Field（定義が無ければ undefined） */
  fields: DataTypeField[] | undefined;
  /** NodeSet が定義する DataType ノード（DataType の候補に加える） */
  dataTypes: UANode[];
  onUpdate: (fields: DataTypeField[]) => void;
}

/** 編集中の Field 1 行分。`field` は元の Field（画面に出さない属性を残すため） */
interface Row {
  key: number;
  field: DataTypeField;
  name: string;
  dataType: string;
  valueRank: number;
  arrayDimensions: string;
  isOptional: boolean;
  value: string;
  description: string;
}

const KIND_LABELS: Record<DefinitionKind, string> = {
  structure: 'Structure',
  union: 'Union',
  enumeration: 'Enumeration',
  optionSet: 'OptionSet',
};

const NEW_FIELD: DataTypeField = {
  name: '',
  dataType: 'i=24',
  valueRank: -1,
  maxStringLength: 0,
  isOptional: false,
  allowSubTypes: false,
};

function hasValues(kind: DefinitionKind) {
  return kind === 'enumeration' || kind === 'optionSet';
}

function toRow(field: DataTypeField, key: number): Row {
  return {
    key,
    field,
    name: field.name,
    dataType: builtInTypeName(field.dataType),
    valueRank: field.valueRank,
    arrayDimensions: field.arrayDimensions ?? '',
    isOptional: field.isOptional,
    value: field.value === undefined ? '' : String(field.value),
    description: field.descriptions?.[0]?.text ?? '',
  };
}

/** 行を Field に戻す。1 つ目の Description だけを書き換え、翻訳は残す */
function toField(row: Row, kind: DefinitionKind): DataTypeField {
  const [first, ...translations] = row.field.descriptions ?? [];
  const text = row.description.trim();
  const descriptions = text ? [{ ...first, text }, ...translations] : translations;
  const dimensions = row.arrayDimensions.trim();
  return {
    ...row.field,
    name: row.name.trim(),
    descriptions: descriptions.length > 0 ? descriptions : undefined,
    ...(hasValues(kind)
      ? { value: Number(row.value.trim()) }
      : {
          dataType: row.dataType.trim(),
          valueRank: row.valueRank,
          arrayDimensions: dimensions || undefined,
          isOptional: row.isOptional,
        }),
  };
}

function isComplete(row: Row, kind: DefinitionKind) {
  if (row.name.trim() === '') {
    return false;
  }
  return hasValues(kind) ? /^-?\d+$/.test(row.value.trim()) : row.dataType.trim() !== '';
}

/** DataType の定義（Structure・Union の Field、Enumeration・OptionSet の値）の編集フォーム */
export function DataTypeDefinitionForm({
  kind,
  fields: initial = [],
  dataTypes,
  onUpdate,
}: DataTypeDefinitionFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [rows, setRows] = useState<Row[]>(() => initial.map(toRow));
  const nextKey = useRef(rows.length);
  const withValues = hasValues(kind);
  const columns = withValues
    ? ['Name', 'Value', 'Description']
    : [
        'Name',
        'DataType',
        'ValueRank',
        'ArrayDimensions',
        ...(kind === 'structure' ? ['IsOptional'] : []),
        'Description',
      ];

  const edited = rows.map((row) => toField(row, kind));
  const original = initial.map((field, i) => toField(toRow(field, i), kind));
  const changed = JSON.stringify(edited) !== JSON.stringify(original);
  const canApply = changed && rows.every((row) => isComplete(row, kind));

  const update = (index: number, change: Partial<Row>) =>
    setRows((current) => current.map((row, i) => (i === index ? { ...row, ...change } : row)));

  const add = () =>
    setRows((current) => {
      // 列挙値・ビット位置は今の最大値の次から振る
      const values = current.map((row) => Number(row.value)).filter(Number.isInteger);
      const next = values.length > 0 ? Math.max(...values) + 1 : 0;
      const row = toRow(NEW_FIELD, nextKey.current++);
      return [...current, { ...row, dataType: '', value: withValues ? String(next) : '' }];
    });

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (canApply) {
      onUpdate(edited);
    }
  };

  return (
    <form className="row-editor" onSubmit={handleSubmit} aria-labelledby={`${id}-heading`}>
      <h3 id={`${id}-heading`}>{`Definition (${KIND_LABELS[kind]})`}</h3>
      {rows.length === 0 ? (
        <p className="placeholder">{t.noFields}</p>
      ) : (
        <table>
          <thead>
            <tr>
              {columns.map((column) => (
                <th key={column}>{column}</th>
              ))}
              <th>
                <span className="visually-hidden">{t.actions}</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row, i) => {
              const n = i + 1;
              return (
                <tr key={row.key}>
                  <td>
                    <input
                      aria-label={`Name ${n}`}
                      value={row.name}
                      onChange={(e) => update(i, { name: e.target.value })}
                    />
                  </td>
                  {withValues ? (
                    <td>
                      <input
                        aria-label={`Value ${n}`}
                        inputMode="numeric"
                        value={row.value}
                        onChange={(e) => update(i, { value: e.target.value })}
                      />
                    </td>
                  ) : (
                    <>
                      <td>
                        <input
                          aria-label={`DataType ${n}`}
                          list={`${id}-data-types`}
                          value={row.dataType}
                          placeholder="Double"
                          onChange={(e) => update(i, { dataType: e.target.value })}
                        />
                      </td>
                      <td>
                        <select
                          aria-label={`ValueRank ${n}`}
                          value={row.valueRank}
                          onChange={(e) => update(i, { valueRank: Number(e.target.value) })}
                        >
                          <ValueRankOptions valueRank={row.valueRank} />
                        </select>
                      </td>
                      <td>
                        <input
                          aria-label={`ArrayDimensions ${n}`}
                          value={row.arrayDimensions}
                          placeholder="3,4"
                          onChange={(e) => update(i, { arrayDimensions: e.target.value })}
                        />
                      </td>
                      {kind === 'structure' && (
                        <td className="checkbox-cell">
                          <input
                            type="checkbox"
                            aria-label={`IsOptional ${n}`}
                            checked={row.isOptional}
                            onChange={(e) => update(i, { isOptional: e.target.checked })}
                          />
                        </td>
                      )}
                    </>
                  )}
                  <td>
                    <input
                      aria-label={`Description ${n}`}
                      value={row.description}
                      onChange={(e) => update(i, { description: e.target.value })}
                    />
                  </td>
                  <RowActions
                    index={i}
                    count={rows.length}
                    labels={{
                      up: t.moveFieldUp(n),
                      down: t.moveFieldDown(n),
                      remove: t.removeField(n),
                    }}
                    onMove={(offset) => setRows((current) => moveItem(current, i, offset))}
                    onRemove={() => setRows((current) => current.filter((_, j) => j !== i))}
                  />
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
      {!withValues && <DataTypeOptions id={`${id}-data-types`} dataTypes={dataTypes} />}
      <div className="form-buttons">
        <button type="button" onClick={add}>
          {t.addField}
        </button>
        <button type="submit" disabled={!canApply}>
          {t.apply}
        </button>
      </div>
    </form>
  );
}
