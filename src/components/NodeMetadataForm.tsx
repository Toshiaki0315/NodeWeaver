import { useId, useRef, useState, type FormEvent } from 'react';
import type { LocalizedText, NodeMetadata, ReleaseStatus, UANode } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

const RELEASE_STATUSES: ReleaseStatus[] = ['Released', 'Draft', 'Deprecated'];

interface Row {
  key: number;
  locale: string;
  text: string;
}

const toRows = (texts: LocalizedText[] = []): Row[] =>
  texts.map((text, key) => ({ key, locale: text.locale ?? '', text: text.text }));

/** 文が空の翻訳は送らない */
const toTexts = (rows: Row[]): LocalizedText[] =>
  rows
    .filter((row) => row.text.trim() !== '')
    .map((row) => ({ locale: row.locale.trim(), text: row.text }));

const optional = (text: string) => text.trim() || undefined;

interface TranslationsProps {
  /** 翻訳する属性（DisplayName または Description） */
  attribute: 'DisplayName' | 'Description';
  rows: Row[];
  onChange: (rows: Row[]) => void;
}

/** 2 つ目以降のロケールの文を、行ごとに編集する */
function Translations({ attribute, rows, onChange }: TranslationsProps) {
  const { t } = useI18n();
  const nextKey = useRef(rows.length);
  const update = (index: number, change: Partial<Row>) =>
    onChange(rows.map((row, i) => (i === index ? { ...row, ...change } : row)));
  return (
    <fieldset className="translations">
      <legend>{t.translationsOf(attribute)}</legend>
      {rows.map((row, i) => (
        <div key={row.key} className="translation-row">
          <input
            aria-label={t.translationLocale(attribute, i + 1)}
            className="locale"
            value={row.locale}
            placeholder="ja"
            onChange={(e) => update(i, { locale: e.target.value })}
          />
          <input
            aria-label={t.translationText(attribute, i + 1)}
            value={row.text}
            onChange={(e) => update(i, { text: e.target.value })}
          />
          <button
            type="button"
            aria-label={t.removeTranslation(attribute, i + 1)}
            onClick={() => onChange(rows.filter((_, j) => j !== i))}
          >
            ×
          </button>
        </div>
      ))}
      <button
        type="button"
        onClick={() => onChange([...rows, { key: nextKey.current++, locale: '', text: '' }])}
      >
        {t.addTranslation(attribute)}
      </button>
    </fieldset>
  );
}

interface NodeMetadataFormProps {
  node: UANode;
  onUpdate: (metadata: NodeMetadata) => void;
}

/**
 * SymbolicName・ReleaseStatus・Category・Documentation と、2 つ目以降のロケールの
 * DisplayName・Description を編集する。ノードや内容が変わったら親が key で作り直す
 */
export function NodeMetadataForm({ node, onUpdate }: NodeMetadataFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [symbolicName, setSymbolicName] = useState(node.symbolicName ?? '');
  const [releaseStatus, setReleaseStatus] = useState<ReleaseStatus>(
    node.releaseStatus ?? 'Released',
  );
  const [categories, setCategories] = useState((node.categories ?? []).join(', '));
  const [documentation, setDocumentation] = useState(node.documentation ?? '');
  const [displayNames, setDisplayNames] = useState(() => toRows(node.additionalDisplayNames));
  const [descriptions, setDescriptions] = useState(() => toRows(node.additionalDescriptions));

  const metadata = (
    symbolic: string,
    status: ReleaseStatus,
    categoryList: string,
    doc: string,
    names: Row[],
    texts: Row[],
  ): NodeMetadata => ({
    symbolicName: optional(symbolic),
    releaseStatus: status,
    categories: categoryList
      .split(',')
      .map((category) => category.trim())
      .filter((category) => category !== ''),
    documentation: optional(doc),
    displayNames: toTexts(names),
    descriptions: toTexts(texts),
  });
  const edited = metadata(
    symbolicName,
    releaseStatus,
    categories,
    documentation,
    displayNames,
    descriptions,
  );
  const original = metadata(
    node.symbolicName ?? '',
    node.releaseStatus ?? 'Released',
    (node.categories ?? []).join(','),
    node.documentation ?? '',
    toRows(node.additionalDisplayNames),
    toRows(node.additionalDescriptions),
  );
  const changed = JSON.stringify(edited) !== JSON.stringify(original);

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (changed) {
      onUpdate(edited);
    }
  };

  return (
    <form
      className="variable-attributes node-metadata"
      onSubmit={handleSubmit}
      aria-labelledby={`${id}-heading`}
    >
      <h3 id={`${id}-heading`}>{t.moreAttributes}</h3>
      <label htmlFor={`${id}-symbolic`}>SymbolicName</label>
      <input
        id={`${id}-symbolic`}
        value={symbolicName}
        onChange={(e) => setSymbolicName(e.target.value)}
      />
      <label htmlFor={`${id}-status`}>ReleaseStatus</label>
      <select
        id={`${id}-status`}
        value={releaseStatus}
        onChange={(e) => setReleaseStatus(e.target.value as ReleaseStatus)}
      >
        {RELEASE_STATUSES.map((status) => (
          <option key={status}>{status}</option>
        ))}
      </select>
      <label htmlFor={`${id}-category`}>Category</label>
      <input
        id={`${id}-category`}
        value={categories}
        placeholder="A, B"
        onChange={(e) => setCategories(e.target.value)}
      />
      <label htmlFor={`${id}-documentation`}>Documentation</label>
      <input
        id={`${id}-documentation`}
        value={documentation}
        onChange={(e) => setDocumentation(e.target.value)}
      />
      <Translations attribute="DisplayName" rows={displayNames} onChange={setDisplayNames} />
      <Translations attribute="Description" rows={descriptions} onChange={setDescriptions} />
      <button type="submit" disabled={!changed}>
        {t.apply}
      </button>
    </form>
  );
}
