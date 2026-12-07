import { useId, type KeyboardEvent } from 'react';
import type { CsvRow } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

interface CsvNodesDialogProps {
  /** 読み込んだ CSV のファイル名 */
  fileName: string;
  /** 各行から作るノード（読めなかったときは null） */
  rows: CsvRow[] | null;
  /** 読み込み・追加に失敗した理由 */
  error?: string;
  /** 別の CSV ファイルを選ぶ */
  onPick: () => void;
  /** 問題の無い行のノードを作る */
  onAdd: () => void;
  onClose: () => void;
}

/** CSV の各行から作るノードと問題を確かめてから、ノードをまとめて追加するダイアログ */
export function CsvNodesDialog({
  fileName,
  rows,
  error,
  onPick,
  onAdd,
  onClose,
}: CsvNodesDialogProps) {
  const id = useId();
  const { t } = useI18n();
  const adding = rows?.filter((row) => row.problems.length === 0).length ?? 0;
  const skipped = (rows?.length ?? 0) - adding;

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
        className="dialog csv-dialog"
        onKeyDown={handleKeyDown}
      >
        <h2 id={`${id}-title`}>{t.csvNodesTitle}</h2>
        <p className="dialog-help">{t.csvNodesHelp}</p>
        <p className="csv-file-name">{fileName}</p>
        {rows && (
          <>
            <p>{t.csvSummary(adding, skipped)}</p>
            <div className="csv-table">
              <table>
                <thead>
                  <tr>
                    <th>{t.csvLine}</th>
                    <th>NodeClass</th>
                    <th>BrowseName</th>
                    <th>NodeId</th>
                    <th>{t.csvParent}</th>
                    <th>ModellingRule</th>
                    <th>{t.csvProblems}</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((row) => (
                    <tr
                      key={row.line}
                      className={row.problems.length > 0 ? 'csv-row-problem' : undefined}
                    >
                      <td>{row.line}</td>
                      <td>{row.nodeClass}</td>
                      <td>{row.browseName}</td>
                      <td>{row.nodeId ?? ''}</td>
                      <td>{row.parent ?? ''}</td>
                      <td>{row.modellingRule ?? ''}</td>
                      <td>{row.problems.map((problem) => t.csvProblem(problem)).join(' / ')}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        )}
        {error && (
          <p role="alert" className="error-text">
            {error}
          </p>
        )}
        <div className="dialog-buttons">
          <button type="button" onClick={onAdd} disabled={adding === 0}>
            {t.addCsvNodes(adding)}
          </button>
          <button type="button" onClick={onPick}>
            {t.chooseAnotherFile}
          </button>
          <button type="button" onClick={onClose}>
            {t.cancel}
          </button>
        </div>
      </div>
    </div>
  );
}
