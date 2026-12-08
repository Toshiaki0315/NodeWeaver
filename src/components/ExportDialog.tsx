import { useId, useState, type FormEvent, type KeyboardEvent } from 'react';
import type { ExportFormat, ReleaseStatus } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

/** 書き出すノード（選んだノードとその子孫か、すべて） */
export type ExportScope = 'selected' | 'all';

/** 書き出しから除ける ReleaseStatus */
const OPTIONAL_STATUSES = ['Draft', 'Deprecated'] as const;
type OptionalStatus = (typeof OPTIONAL_STATUSES)[number];

interface ExportDialogProps {
  /** 選んでいるノードの数 */
  selectedCount: number;
  /** ReleaseStatus が Draft・Deprecated のノードの数 */
  releaseCounts?: Record<OptionalStatus, number>;
  /** 前回の書き出しに失敗した理由 */
  error?: string;
  /** 書き出し先を選んで書き出す */
  onExport: (scope: ExportScope, format: ExportFormat, excluded: ReleaseStatus[]) => void;
  onClose: () => void;
}

/** ノードの一覧を CSV・Markdown の表として、NodeSet2.xml として、または DataType を XML Schema・JSON Schema として書き出すダイアログ */
export function ExportDialog({
  selectedCount,
  releaseCounts = { Draft: 0, Deprecated: 0 },
  error,
  onExport,
  onClose,
}: ExportDialogProps) {
  const id = useId();
  const { t } = useI18n();
  const [scope, setScope] = useState<ExportScope>(selectedCount > 0 ? 'selected' : 'all');
  const [format, setFormat] = useState<ExportFormat>('csv');
  const [excluded, setExcluded] = useState<ReleaseStatus[]>([]);

  const toggleStatus = (status: OptionalStatus) =>
    setExcluded((current) =>
      current.includes(status) ? current.filter((s) => s !== status) : [...current, status],
    );

  const handleKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      onClose();
    }
  };

  const handleExport = (event: FormEvent) => {
    event.preventDefault();
    onExport(scope, format, excluded);
  };

  const scopes: { value: ExportScope; label: string; disabled?: boolean }[] = [
    { value: 'selected', label: t.exportSelected(selectedCount), disabled: selectedCount === 0 },
    { value: 'all', label: t.exportAll },
  ];
  const formats: { value: ExportFormat; label: string }[] = [
    { value: 'csv', label: 'CSV' },
    { value: 'markdown', label: 'Markdown' },
    { value: 'nodeSet', label: 'NodeSet2 XML' },
    { value: 'xmlSchema', label: 'XML Schema (XSD)' },
    { value: 'jsonSchema', label: 'JSON Schema' },
    { value: 'modelDesign', label: 'ModelDesign XML' },
    { value: 'binarySchema', label: 'Binary Schema (BSD)' },
  ];

  return (
    <div className="dialog-backdrop">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={`${id}-title`}
        className="dialog export-dialog"
        onKeyDown={handleKeyDown}
      >
        <h2 id={`${id}-title`}>{t.exportNodesTitle}</h2>
        <p className="dialog-help">{t.exportNodesHelp}</p>
        <form onSubmit={handleExport}>
          <fieldset>
            <legend>{t.exportScope}</legend>
            {scopes.map((option) => (
              <label key={option.value} className="radio-option">
                <input
                  type="radio"
                  name={`${id}-scope`}
                  value={option.value}
                  checked={scope === option.value}
                  disabled={option.disabled}
                  onChange={() => setScope(option.value)}
                />
                {option.label}
              </label>
            ))}
          </fieldset>
          <fieldset>
            <legend>{t.exportFormat}</legend>
            {formats.map((option) => (
              <label key={option.value} className="radio-option">
                <input
                  type="radio"
                  name={`${id}-format`}
                  value={option.value}
                  checked={format === option.value}
                  onChange={() => setFormat(option.value)}
                />
                {option.label}
              </label>
            ))}
          </fieldset>
          <fieldset>
            <legend>{t.exportReleaseStatus}</legend>
            <p className="dialog-help">{t.exportReleaseStatusHelp}</p>
            {OPTIONAL_STATUSES.map((status) => (
              <label key={status} className="radio-option">
                <input
                  type="checkbox"
                  checked={!excluded.includes(status)}
                  onChange={() => toggleStatus(status)}
                />
                {t.includeReleaseStatus(status, releaseCounts[status])}
              </label>
            ))}
          </fieldset>
          {error && (
            <p role="alert" className="error-text">
              {error}
            </p>
          )}
          <div className="dialog-buttons">
            <button type="submit">{t.exportButton}</button>
            <button type="button" onClick={onClose}>
              {t.close}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
