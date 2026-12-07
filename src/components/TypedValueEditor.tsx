import { useId } from 'react';
import type { FieldLayout, TypeLayout, Value } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';
import {
  defaultFieldValue,
  defaultValue,
  matrixPosition,
  parseSize,
  resizeMatrix,
  typeName,
} from './typedValue';

interface TypedValueEditorProps {
  layout: TypeLayout;
  value: Value;
  onChange: (value: Value) => void;
}

/** DataType の定義に沿った値（列挙型・Structure・配列・多次元配列）の編集欄 */
export function TypedValueEditor({ layout, value, onChange }: TypedValueEditorProps) {
  const name = typeName(layout);
  switch (value.kind) {
    case 'array':
      return (
        <ItemsEditor
          legend={`Value (${name}[])`}
          layout={layout}
          items={value.items}
          onChange={(items) => onChange({ kind: 'array', items })}
        />
      );
    case 'matrix':
      return (
        <MatrixEditor
          legend={`Value (${name}[${','.repeat(value.dimensions.length - 1)}])`}
          layout={layout}
          dimensions={value.dimensions}
          items={value.items}
          onChange={onChange}
        />
      );
    default:
      return (
        <ValueInput label={`Value (${name})`} layout={layout} value={value} onChange={onChange} />
      );
  }
}

interface ValueInputProps {
  label: string;
  layout: TypeLayout;
  value: Value;
  onChange: (value: Value) => void;
}

/** 1 つの値の入力欄（組み込み型は文字列、列挙型は選択肢、Structure はフィールドのまとまり） */
function ValueInput({ label, layout, value, onChange }: ValueInputProps) {
  const id = useId();
  if (layout.kind === 'structure') {
    return (
      <StructureEditor
        legend={label}
        fields={layout.fields}
        values={value.kind === 'structure' ? value.fields : []}
        onChange={(fields) => onChange({ kind: 'structure', fields })}
      />
    );
  }
  const text = value.kind === 'scalar' ? value.text : '';
  const setText = (text: string) => onChange({ kind: 'scalar', text });
  return (
    <>
      <label htmlFor={id}>{label}</label>
      {layout.kind === 'enum' ? (
        <select id={id} value={text} onChange={(e) => setText(e.target.value)}>
          {layout.choices.map((choice) => (
            <option key={choice.value} value={String(choice.value)}>
              {`${choice.name} (${choice.value})`}
            </option>
          ))}
        </select>
      ) : (
        <input id={id} value={text} onChange={(e) => setText(e.target.value)} />
      )}
    </>
  );
}

interface StructureEditorProps {
  legend: string;
  fields: FieldLayout[];
  values: (Value | null)[];
  onChange: (values: (Value | null)[]) => void;
}

/** Structure のフィールドの編集欄。省略できるフィールドは含めるかどうかを選ぶ */
function StructureEditor({ legend, fields, values, onChange }: StructureEditorProps) {
  const { t } = useI18n();
  const replace = (index: number, value: Value | null) =>
    onChange(fields.map((_, i) => (i === index ? value : (values[i] ?? null))));

  return (
    <fieldset className="structure-fields">
      <legend>{legend}</legend>
      {fields.map((field, index) => {
        const value = values[index] ?? null;
        const name = typeName(field.layout);
        return (
          <div key={field.name} className="structure-field">
            {field.optional && (
              <label className="checkbox">
                <input
                  type="checkbox"
                  checked={value !== null}
                  onChange={(e) =>
                    replace(index, e.target.checked ? defaultFieldValue(field) : null)
                  }
                />
                {t.includeField(field.name)}
              </label>
            )}
            {value !== null &&
              (field.isArray ? (
                <ItemsEditor
                  legend={`${field.name} (${name}[])`}
                  layout={field.layout}
                  items={value.kind === 'array' ? value.items : []}
                  onChange={(items) => replace(index, { kind: 'array', items })}
                />
              ) : (
                <ValueInput
                  label={`${field.name} (${name})`}
                  layout={field.layout}
                  value={value}
                  onChange={(value) => replace(index, value)}
                />
              ))}
          </div>
        );
      })}
    </fieldset>
  );
}

interface ItemsEditorProps {
  /** 配列のまとまりの見出し（例: `Value (Int32[])`） */
  legend: string;
  layout: TypeLayout;
  items: Value[];
  onChange: (items: Value[]) => void;
}

/** 1 次元配列の要素を、1 つずつ編集・追加・削除する */
function ItemsEditor({ legend, layout, items, onChange }: ItemsEditorProps) {
  const { t } = useI18n();
  return (
    <fieldset className="value-items">
      <legend>{legend}</legend>
      {items.length === 0 && <p className="hint">{t.noItems}</p>}
      {items.map((item, index) => (
        <div key={index} className="value-item">
          <ValueInput
            label={t.itemLabel(index + 1)}
            layout={layout}
            value={item}
            onChange={(value) => onChange(items.map((old, i) => (i === index ? value : old)))}
          />
          <button
            type="button"
            aria-label={t.removeItem(index + 1)}
            title={t.removeItem(index + 1)}
            onClick={() => onChange(items.filter((_, i) => i !== index))}
          >
            ×
          </button>
        </div>
      ))}
      <button type="button" onClick={() => onChange([...items, defaultValue(layout)])}>
        {t.addItem}
      </button>
    </fieldset>
  );
}

interface MatrixEditorProps {
  legend: string;
  layout: TypeLayout;
  dimensions: number[];
  items: Value[];
  onChange: (value: Value) => void;
}

/** 多次元配列の大きさと要素の編集欄。要素は各次元の添字（例: `[0, 1]`）で示す */
function MatrixEditor({ legend, layout, dimensions, items, onChange }: MatrixEditorProps) {
  const id = useId();
  const { t } = useI18n();
  const resize = (axis: number, text: string) =>
    onChange(
      resizeMatrix(
        layout,
        { dimensions, items },
        dimensions.map((size, k) => (k === axis ? parseSize(text) : size)),
      ),
    );

  return (
    <fieldset className="value-items">
      <legend>{legend}</legend>
      <div className="structure-fields">
        {dimensions.map((size, axis) => (
          <div key={axis} className="structure-field">
            <label htmlFor={`${id}-${axis}`}>{t.dimensionLabel(axis + 1)}</label>
            <input
              id={`${id}-${axis}`}
              type="number"
              min={0}
              value={size}
              onChange={(e) => resize(axis, e.target.value)}
            />
          </div>
        ))}
      </div>
      {items.length === 0 && <p className="hint">{t.noItems}</p>}
      <div className="structure-fields">
        {items.map((item, index) => (
          <div key={index} className="structure-field">
            <ValueInput
              label={`[${matrixPosition(index, dimensions).join(', ')}]`}
              layout={layout}
              value={item}
              onChange={(value) =>
                onChange({
                  kind: 'matrix',
                  dimensions,
                  items: items.map((old, i) => (i === index ? value : old)),
                })
              }
            />
          </div>
        ))}
      </div>
    </fieldset>
  );
}
