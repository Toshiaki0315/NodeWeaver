import { useId } from 'react';
import type { NodeIdAssignment } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';
import { Dialog } from './Dialog';
import { ErrorText } from './ErrorText';

interface NodeIdAssignmentDialogProps {
  /** 読み込んだ CSV のファイル名 */
  fileName: string;
  /** CSV に合わせた NodeId の割り当て（読めなかったときは null） */
  plan: NodeIdAssignment | null;
  /** 読み込み・割り当てに失敗した理由 */
  error?: string;
  /** 別の CSV ファイルを選ぶ */
  onPick: () => void;
  /** NodeId を変える */
  onAssign: () => void;
  onClose: () => void;
}

/** UA-ModelCompiler 形式の NodeId 一覧 CSV に合わせて変える NodeId を確かめてから変えるダイアログ */
export function NodeIdAssignmentDialog({
  fileName,
  plan,
  error,
  onPick,
  onAssign,
  onClose,
}: NodeIdAssignmentDialogProps) {
  const id = useId();
  const { t } = useI18n();
  const count = plan?.assigned.length ?? 0;

  return (
    <Dialog titleId={`${id}-title`} className="csv-dialog" onClose={onClose}>
      <h2 id={`${id}-title`}>{t.nodeIdAssignmentTitle}</h2>
      <p className="dialog-help">{t.nodeIdAssignmentHelp}</p>
      <p className="csv-file-name">{fileName}</p>
      {plan && (
        <>
          {count === 0 ? (
            <p>{t.nodeIdUnchanged}</p>
          ) : (
            <div className="csv-table">
              <table>
                <thead>
                  <tr>
                    <th>SymbolicName</th>
                    <th>{t.currentNodeId}</th>
                    <th>{t.newNodeId}</th>
                  </tr>
                </thead>
                <tbody>
                  {plan.assigned.map((row) => (
                    <tr key={row.from}>
                      <td>{row.symbolicName}</td>
                      <td>{row.from}</td>
                      <td>{row.to}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          <ul className="node-id-problems">
            {plan.unmatched.length > 0 && <li>{t.nodeIdsUnmatched(plan.unmatched)}</li>}
            {plan.ambiguous.length > 0 && <li>{t.nodeIdsAmbiguous(plan.ambiguous)}</li>}
            {plan.conflicts.map((conflict) => (
              <li key={`${conflict.symbolicName}-${conflict.nodeId}`}>
                {t.nodeIdConflict(conflict.nodeId, conflict.symbolicName)}
              </li>
            ))}
            {plan.invalidLines.length > 0 && <li>{t.nodeIdInvalidLines(plan.invalidLines)}</li>}
          </ul>
        </>
      )}
      <ErrorText message={error} />
      <div className="dialog-buttons">
        <button type="button" onClick={onAssign} disabled={count === 0}>
          {t.assignNodeIds(count)}
        </button>
        <button type="button" onClick={onPick}>
          {t.chooseAnotherFile}
        </button>
        <button type="button" onClick={onClose}>
          {t.cancel}
        </button>
      </div>
    </Dialog>
  );
}
