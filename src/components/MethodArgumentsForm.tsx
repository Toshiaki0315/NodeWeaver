import { useId, useRef, useState, type FormEvent } from 'react';
import type { Argument, ArgumentDirection, UANode } from '../types/nodeset';
import { builtInTypeName } from './format';
import { DataTypeOptions, RowActions, ValueRankOptions, moveItem } from './rowEditing';
import { useI18n } from '../i18n/I18nProvider';

interface MethodArgumentsFormProps {
  direction: ArgumentDirection;
  /** 今の引数（値を読めなければ null） */
  arguments: Argument[] | null;
  /** NodeSet が定義する DataType ノード（DataType の候補に加える） */
  dataTypes: UANode[];
  onUpdate: (args: Argument[]) => void;
}

/** 編集中の引数 1 行分。`key` は並べ替えても行を見分けるための番号 */
interface Row {
  key: number;
  name: string;
  dataType: string;
  valueRank: number;
  arrayDimensions: string;
  description: string;
  /** 元の Description のロケール（説明を書き換えても残す） */
  locale?: string;
}

const COLUMNS = ['Name', 'DataType', 'ValueRank', 'ArrayDimensions', 'Description'] as const;

function toRow(argument: Argument, key: number): Row {
  return {
    key,
    name: argument.name,
    dataType: builtInTypeName(argument.dataType),
    valueRank: argument.valueRank,
    arrayDimensions: argument.arrayDimensions ?? '',
    description: argument.description?.text ?? '',
    locale: argument.description?.locale,
  };
}

function toArgument(row: Row): Argument {
  const dimensions = row.arrayDimensions.trim();
  const description = row.description.trim();
  return {
    name: row.name.trim(),
    dataType: row.dataType.trim(),
    valueRank: row.valueRank,
    ...(dimensions && { arrayDimensions: dimensions }),
    ...(description && {
      description: {
        ...(row.locale && { locale: row.locale }),
        text: description,
      },
    }),
  };
}

/** Method の InputArguments / OutputArguments の編集フォーム */
export function MethodArgumentsForm({
  direction,
  arguments: initial,
  dataTypes,
  onUpdate,
}: MethodArgumentsFormProps) {
  const id = useId();
  const { t } = useI18n();
  const heading = direction === 'input' ? 'InputArguments' : 'OutputArguments';
  const [rows, setRows] = useState<Row[]>(() => (initial ?? []).map(toRow));
  const nextKey = useRef(rows.length);

  if (initial === null) {
    return (
      <section className="row-editor" aria-labelledby={`${id}-heading`}>
        <h3 id={`${id}-heading`}>{heading}</h3>
        <p className="hint">{t.argumentsNotEditable}</p>
      </section>
    );
  }

  const edited = rows.map(toArgument);
  const changed =
    JSON.stringify(edited) !== JSON.stringify(initial.map((a, i) => toArgument(toRow(a, i))));
  const complete = edited.every((argument) => argument.name !== '' && argument.dataType !== '');
  const canApply = changed && complete;

  const update = (index: number, change: Partial<Row>) =>
    setRows((current) => current.map((row, i) => (i === index ? { ...row, ...change } : row)));

  const add = () =>
    setRows((current) => [
      ...current,
      {
        key: nextKey.current++,
        name: '',
        dataType: '',
        valueRank: -1,
        arrayDimensions: '',
        description: '',
      },
    ]);

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (canApply) {
      onUpdate(edited);
    }
  };

  return (
    <form className="row-editor" onSubmit={handleSubmit} aria-labelledby={`${id}-heading`}>
      <h3 id={`${id}-heading`}>{heading}</h3>
      {rows.length === 0 ? (
        <p className="placeholder">{t.noArguments}</p>
      ) : (
        <table>
          <thead>
            <tr>
              {COLUMNS.map((column) => (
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
                      up: t.moveArgumentUp(n),
                      down: t.moveArgumentDown(n),
                      remove: t.removeArgument(n),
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
      <DataTypeOptions id={`${id}-data-types`} dataTypes={dataTypes} />
      <div className="form-buttons">
        <button type="button" onClick={add}>
          {t.addArgument}
        </button>
        <button type="submit" disabled={!canApply}>
          {t.apply}
        </button>
      </div>
    </form>
  );
}
