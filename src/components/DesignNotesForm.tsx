import { useId, useState, type FormEvent } from 'react';
import type { DesignNotes } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

/** 設計書の項目（表の列の順。Rust 側 `DesignNotes::COLUMNS` と同じ） */
export const DESIGN_NOTE_FIELDS = [
  'owner',
  'updateCycle',
  'retention',
  'errorCondition',
  'verification',
  'remarks',
] as const satisfies readonly (keyof DesignNotes)[];

type Texts = Record<(typeof DESIGN_NOTE_FIELDS)[number], string>;

const toTexts = (notes: DesignNotes | null): Texts =>
  Object.fromEntries(DESIGN_NOTE_FIELDS.map((field) => [field, notes?.[field] ?? ''])) as Texts;

/** 空の項目を除いた設計書の項目 */
const toNotes = (texts: Texts): DesignNotes =>
  Object.fromEntries(
    DESIGN_NOTE_FIELDS.map((field) => [field, texts[field].trim()]).filter(([, text]) => text),
  );

interface DesignNotesFormProps {
  /** ノードに記録した項目（無ければ null） */
  notes: DesignNotes | null;
  onUpdate: (notes: DesignNotes) => void;
}

/**
 * 設計書だけに書く項目（担当・更新周期・保持性・エラー条件・検証方法・備考）を記録する。
 * ノードや内容が変わったら親が key で作り直す
 */
export function DesignNotesForm({ notes, onUpdate }: DesignNotesFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [texts, setTexts] = useState(() => toTexts(notes));
  const edited = toNotes(texts);
  const changed = JSON.stringify(edited) !== JSON.stringify(toNotes(toTexts(notes)));

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (changed) {
      onUpdate(edited);
    }
  };

  return (
    <form
      className="variable-attributes design-notes"
      onSubmit={handleSubmit}
      aria-labelledby={`${id}-heading`}
    >
      <h3 id={`${id}-heading`}>{t.designNotes}</h3>
      <p className="dialog-help">{t.designNotesHelp}</p>
      {DESIGN_NOTE_FIELDS.map((field) => (
        <div key={field} className="design-note">
          <label htmlFor={`${id}-${field}`}>{t.designNoteFields[field]}</label>
          {field === 'remarks' ? (
            <textarea
              id={`${id}-${field}`}
              value={texts[field]}
              onChange={(e) => setTexts({ ...texts, [field]: e.target.value })}
            />
          ) : (
            <input
              id={`${id}-${field}`}
              value={texts[field]}
              onChange={(e) => setTexts({ ...texts, [field]: e.target.value })}
            />
          )}
        </div>
      ))}
      <button type="submit" disabled={!changed}>
        {t.apply}
      </button>
    </form>
  );
}
