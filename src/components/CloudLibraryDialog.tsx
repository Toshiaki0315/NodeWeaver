import { useId, useState, type FormEvent, type KeyboardEvent } from 'react';
import type { CloudNodeSet } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

interface CloudLibraryDialogProps {
  /** API キーを設定してあるか */
  hasApiKey: boolean;
  /** 検索結果（まだ探していなければ null） */
  results: CloudNodeSet[] | null;
  /** 続きの検索結果があるかもしれないか */
  canLoadMore: boolean;
  /** 通信しているか */
  busy: boolean;
  /** 前回の操作に失敗した理由 */
  error?: string;
  /** API キーを保存する（空なら削除する） */
  onSaveApiKey: (key: string) => void;
  onSearch: (query: string) => void;
  onLoadMore: () => void;
  onUseAsReference: (nodeset: CloudNodeSet) => void;
  onImportFrom: (nodeset: CloudNodeSet) => void;
  onClose: () => void;
}

/** UA Cloud Library で NodeSet を探し、参照用 NodeSet や取り込み元として使うダイアログ */
export function CloudLibraryDialog({
  hasApiKey,
  results,
  canLoadMore,
  busy,
  error,
  onSaveApiKey,
  onSearch,
  onLoadMore,
  onUseAsReference,
  onImportFrom,
  onClose,
}: CloudLibraryDialogProps) {
  const id = useId();
  const { t } = useI18n();
  const [apiKey, setApiKey] = useState('');
  const [query, setQuery] = useState('');
  const canSearch = hasApiKey && !busy;

  const handleKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      onClose();
    }
  };

  const handleSaveApiKey = () => {
    onSaveApiKey(apiKey.trim());
    setApiKey('');
  };

  const handleSearch = (event: FormEvent) => {
    event.preventDefault();
    if (canSearch) {
      onSearch(query);
    }
  };

  return (
    <div className="dialog-backdrop">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={`${id}-title`}
        className="dialog cloud-library-dialog"
        onKeyDown={handleKeyDown}
      >
        <h2 id={`${id}-title`}>{t.cloudLibraryTitle}</h2>
        <p className="dialog-help">{t.cloudLibraryHelp}</p>
        <fieldset className="cloud-api-key">
          <legend>{t.apiKey}</legend>
          <p>{hasApiKey ? t.apiKeySet : t.apiKeyMissing}</p>
          <div className="cloud-row">
            <input
              type="password"
              aria-label={t.apiKey}
              autoComplete="off"
              value={apiKey}
              onChange={(event) => setApiKey(event.target.value)}
            />
            <button type="button" disabled={apiKey.trim() === ''} onClick={handleSaveApiKey}>
              {t.saveApiKey}
            </button>
            {hasApiKey && (
              <button type="button" onClick={() => onSaveApiKey('')}>
                {t.deleteApiKey}
              </button>
            )}
          </div>
        </fieldset>
        <form role="search" className="cloud-row" onSubmit={handleSearch}>
          <input
            type="search"
            aria-label={t.cloudKeywords}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
          <button type="submit" disabled={!canSearch}>
            {t.search}
          </button>
        </form>
        {busy && <p role="status">{t.cloudBusy}</p>}
        {results && results.length === 0 && <p>{t.cloudNoResults}</p>}
        {results && results.length > 0 && (
          <div className="csv-table">
            <table>
              <thead>
                <tr>
                  <th>{t.cloudTitleColumn}</th>
                  <th>NamespaceUri</th>
                  <th>Version</th>
                  <th>PublicationDate</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {results.map((nodeset) => (
                  <tr key={nodeset.identifier}>
                    <td>
                      <span title={nodeset.description}>{nodeset.title}</span>
                    </td>
                    <td>{nodeset.namespaceUri}</td>
                    <td>{nodeset.version ?? ''}</td>
                    <td>{nodeset.publicationDate ?? ''}</td>
                    <td className="cloud-actions">
                      <button
                        type="button"
                        aria-label={t.useAsReferenceOf(nodeset.title)}
                        disabled={busy}
                        onClick={() => onUseAsReference(nodeset)}
                      >
                        {t.useAsReference}
                      </button>
                      <button
                        type="button"
                        aria-label={t.importFromCloudOf(nodeset.title)}
                        disabled={busy}
                        onClick={() => onImportFrom(nodeset)}
                      >
                        {t.importFromCloud}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        {error && (
          <p role="alert" className="error-text">
            {error}
          </p>
        )}
        <div className="dialog-buttons">
          {canLoadMore && (
            <button type="button" disabled={busy} onClick={onLoadMore}>
              {t.showMore}
            </button>
          )}
          <button type="button" onClick={onClose}>
            {t.close}
          </button>
        </div>
      </div>
    </div>
  );
}
