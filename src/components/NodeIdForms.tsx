import { useId, useState, type FormEvent } from 'react';
import { useI18n } from '../i18n/I18nProvider';

interface ChangeNodeIdFormProps {
  /** 今の NodeId（入力欄の初期値） */
  nodeId: string;
  onChange: (newNodeId: string) => void;
}

/** ノードの NodeId を変えるフォーム。ノードや内容が変わったら親が key で作り直す */
export function ChangeNodeIdForm({ nodeId, onChange }: ChangeNodeIdFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [newNodeId, setNewNodeId] = useState(nodeId);
  const trimmed = newNodeId.trim();
  const canChange = trimmed !== '' && trimmed !== nodeId;

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (canChange) {
      onChange(trimmed);
    }
  };

  return (
    <form onSubmit={handleSubmit} aria-labelledby={`${id}-title`}>
      <h3 id={`${id}-title`}>{t.changeNodeIdTitle}</h3>
      <p className="dialog-help">{t.changeNodeIdHelp}</p>
      <label htmlFor={`${id}-node-id`}>{t.newNodeId}</label>
      <input
        id={`${id}-node-id`}
        value={newNodeId}
        onChange={(e) => setNewNodeId(e.target.value)}
      />
      <button type="submit" disabled={!canChange}>
        {t.change}
      </button>
    </form>
  );
}

interface RenumberFormProps {
  /** 振り直すノード（子孫を除く）の数 */
  count: number;
  onRenumber: (first: string) => void;
}

/** 選んだノードを子孫ごと、指定した NodeId から順に番号を振り直すフォーム */
export function RenumberForm({ count, onRenumber }: RenumberFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [first, setFirst] = useState('');
  const trimmed = first.trim();

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (trimmed) {
      onRenumber(trimmed);
    }
  };

  return (
    <form onSubmit={handleSubmit} aria-labelledby={`${id}-title`}>
      <h3 id={`${id}-title`}>{t.renumberTitle(count)}</h3>
      <p className="dialog-help">{t.renumberHelp}</p>
      <label htmlFor={`${id}-first`}>{t.firstNodeId}</label>
      <input
        id={`${id}-first`}
        value={first}
        placeholder="ns=1;i=1000"
        onChange={(e) => setFirst(e.target.value)}
      />
      <button type="submit" disabled={!trimmed}>
        {t.renumber}
      </button>
    </form>
  );
}
