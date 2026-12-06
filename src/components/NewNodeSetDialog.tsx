import { useId, useState, type FormEvent, type KeyboardEvent } from 'react';
import { useI18n } from '../i18n/I18nProvider';

interface NewNodeSetDialogProps {
  /** 前回の作成に失敗した理由 */
  error?: string;
  onCreate: (namespaceUri: string) => void;
  onCancel: () => void;
}

/** 新しい NodeSet の名前空間 URI を入力するダイアログ */
export function NewNodeSetDialog({ error, onCreate, onCancel }: NewNodeSetDialogProps) {
  const id = useId();
  const { t } = useI18n();
  const [namespaceUri, setNamespaceUri] = useState('');
  const canCreate = namespaceUri.trim() !== '';

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (canCreate) {
      onCreate(namespaceUri.trim());
    }
  };

  const handleKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      onCancel();
    }
  };

  return (
    <div className="dialog-backdrop">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={`${id}-title`}
        className="dialog"
        onKeyDown={handleKeyDown}
      >
        <form onSubmit={handleSubmit} aria-labelledby={`${id}-title`}>
          <h2 id={`${id}-title`}>{t.newNodeSetTitle}</h2>
          <label htmlFor={`${id}-uri`}>{t.namespaceUri}</label>
          <input
            id={`${id}-uri`}
            value={namespaceUri}
            placeholder="http://example.com/UA/MyModel/"
            autoFocus
            onChange={(e) => setNamespaceUri(e.target.value)}
          />
          {error && (
            <p role="alert" className="error-text">
              {error}
            </p>
          )}
          <div className="dialog-buttons">
            <button type="button" onClick={onCancel}>
              {t.cancel}
            </button>
            <button type="submit" disabled={!canCreate}>
              {t.create}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
