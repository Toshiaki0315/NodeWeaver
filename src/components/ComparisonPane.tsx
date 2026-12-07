import { useId, useState } from 'react';
import type { DiffKind, NodeSetComparison } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

interface ComparisonPaneProps {
  comparison: NodeSetComparison;
  /** 開いている NodeSet のノードを選ぶ */
  onSelect: (nodeId: string) => void;
  /** 同じファイルともう一度比べる（編集した後に） */
  onCompareAgain: () => void;
  onClose: () => void;
}

type Filter = DiffKind | 'all';

/** 開いている NodeSet と別のファイルの違いの一覧（ノードを選びながら見られるよう、画面の下に出す） */
export function ComparisonPane({
  comparison,
  onSelect,
  onCompareAgain,
  onClose,
}: ComparisonPaneProps) {
  const id = useId();
  const { t } = useI18n();
  const [filter, setFilter] = useState<Filter>('all');
  const { nodes } = comparison;
  const count = (kind: DiffKind) => nodes.filter((node) => node.kind === kind).length;
  const shown = filter === 'all' ? nodes : nodes.filter((node) => node.kind === filter);
  const title = t.comparisonTitle(comparison.name);

  return (
    <section className="comparison-pane" aria-label={title}>
      <div className="comparison-header">
        <h2>{title}</h2>
        {nodes.length > 0 ? (
          <>
            <span>{t.comparisonSummary(count('added'), count('removed'), count('changed'))}</span>
            <label htmlFor={`${id}-filter`}>{t.diffFilter}</label>
            <select
              id={`${id}-filter`}
              value={filter}
              onChange={(event) => setFilter(event.target.value as Filter)}
            >
              <option value="all">{t.diffAll}</option>
              <option value="added">{t.diffKinds.added}</option>
              <option value="removed">{t.diffKinds.removed}</option>
              <option value="changed">{t.diffKinds.changed}</option>
            </select>
          </>
        ) : (
          <span>{t.noDifferences}</span>
        )}
        <button type="button" onClick={onCompareAgain}>
          {t.compareAgain}
        </button>
        <button type="button" onClick={onClose}>
          {t.close}
        </button>
      </div>
      {nodes.length > 0 && (
        <>
          <p className="comparison-help">{t.comparisonHelp}</p>
          <table className="comparison-table">
            <thead>
              <tr>
                <th>{t.diffKindColumn}</th>
                <th>NodeClass</th>
                <th>BrowseName</th>
                <th>NodeId</th>
                <th>{t.diffDetailsColumn}</th>
              </tr>
            </thead>
            <tbody>
              {shown.map((node) => (
                <tr key={`${node.kind}:${node.nodeId}`} className={`diff-${node.kind}`}>
                  <td>{t.diffKinds[node.kind]}</td>
                  <td>{node.nodeClass}</td>
                  <td>{node.browseName}</td>
                  <td>
                    {node.kind === 'removed' ? (
                      node.nodeId
                    ) : (
                      <button
                        type="button"
                        className="issue-link"
                        onClick={() => onSelect(node.nodeId)}
                      >
                        {node.nodeId}
                      </button>
                    )}
                  </td>
                  <td>
                    {node.changes && (
                      <ul className="diff-changes">
                        {node.changes.map((change, i) => (
                          <li key={i}>
                            {change.before === undefined ? (
                              <>
                                {t.diffAddedValue(change.attribute)}:{' '}
                                <span className="diff-after">{change.after}</span>
                              </>
                            ) : change.after === undefined ? (
                              <>
                                {t.diffRemovedValue(change.attribute)}:{' '}
                                <span className="diff-before">{change.before}</span>
                              </>
                            ) : (
                              <>
                                {change.attribute}:{' '}
                                <span className="diff-before">{change.before}</span> →{' '}
                                <span className="diff-after">{change.after}</span>
                              </>
                            )}
                          </li>
                        ))}
                      </ul>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
    </section>
  );
}
