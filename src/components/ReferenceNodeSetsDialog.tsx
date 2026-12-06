import { useId, type KeyboardEvent } from 'react';
import type { ReferenceSummary } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

interface ReferenceNodeSetsDialogProps {
  nodesets: ReferenceSummary[];
  /** 前回の読み込み・取り外しに失敗した理由 */
  error?: string;
  /** ファイルを選んで読み込む */
  onLoad: () => void;
  /** `namespaceUri` を定義する NodeSet を外す */
  onRemove: (namespaceUri: string) => void;
  onClose: () => void;
}

/** 参照用に読み込んだ NodeSet（RequiredModel の NodeSet など）の一覧と、読み込み・取り外し */
export function ReferenceNodeSetsDialog({
  nodesets,
  error,
  onLoad,
  onRemove,
  onClose,
}: ReferenceNodeSetsDialogProps) {
  const id = useId();
  const { t } = useI18n();

  const handleKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      onClose();
    }
  };

  return (
    <div className="dialog-backdrop">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={`${id}-title`}
        className="dialog reference-dialog"
        onKeyDown={handleKeyDown}
      >
        <h2 id={`${id}-title`}>{t.referenceNodeSetsTitle}</h2>
        <p className="dialog-help">{t.referenceNodeSetsHelp}</p>
        {nodesets.length === 0 ? (
          <p className="placeholder">{t.noReferenceNodeSets}</p>
        ) : (
          <table>
            <thead>
              <tr>
                <th>{t.file}</th>
                <th>{t.namespace}</th>
                <th>{t.typeCount}</th>
                <th>{t.state}</th>
                <th>
                  <span className="visually-hidden">{t.actions}</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {nodesets.map((nodeset) => (
                <tr key={nodeset.namespaceUri}>
                  <td>{nodeset.name}</td>
                  <td className="reference-uri">{nodeset.namespaceUri}</td>
                  <td>{nodeset.typeCount}</td>
                  <td className={nodeset.available ? undefined : 'placeholder'}>
                    {nodeset.available ? t.referenceAvailable : t.referenceUnavailable}
                  </td>
                  <td>
                    <button
                      type="button"
                      aria-label={t.removeReferenceNodeSet(nodeset.name)}
                      onClick={() => onRemove(nodeset.namespaceUri)}
                    >
                      {t.removeReference}
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        {error && (
          <p role="alert" className="error-text">
            {error}
          </p>
        )}
        <div className="dialog-buttons">
          <button type="button" onClick={onLoad}>
            {t.loadReferenceNodeSet}
          </button>
          <button type="button" onClick={onClose}>
            {t.close}
          </button>
        </div>
      </div>
    </div>
  );
}
