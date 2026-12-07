import { useId } from 'react';
import { useI18n } from '../i18n/I18nProvider';

interface ValueItemsEditorProps {
  /** 配列のまとまりの見出し（例: `Value (Int32[])`） */
  legend: string;
  items: string[];
  onChange: (items: string[]) => void;
}

/** 組み込み型の 1 次元配列の要素を、1 行ずつ編集・追加・削除する */
export function ValueItemsEditor({ legend, items, onChange }: ValueItemsEditorProps) {
  const id = useId();
  const { t } = useI18n();
  const replace = (index: number, text: string) =>
    onChange(items.map((item, i) => (i === index ? text : item)));

  return (
    <fieldset className="value-items">
      <legend>{legend}</legend>
      {items.length === 0 && <p className="hint">{t.noItems}</p>}
      {items.map((item, index) => (
        <div key={index} className="value-item">
          <label htmlFor={`${id}-${index}`}>{t.itemLabel(index + 1)}</label>
          <input
            id={`${id}-${index}`}
            value={item}
            onChange={(e) => replace(index, e.target.value)}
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
      <button type="button" onClick={() => onChange([...items, ''])}>
        {t.addItem}
      </button>
    </fieldset>
  );
}
