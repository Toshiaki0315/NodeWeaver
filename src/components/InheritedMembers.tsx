import type { InheritedMember } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

/** 継承した子ノードの読み込み結果（読み込み中は null） */
export type InheritedMembersResult = { members: InheritedMember[] } | { error: string } | null;

interface InheritedMembersProps {
  result: InheritedMembersResult;
  /** 編集中の NodeSet にある子ノードを選ぶ */
  onSelect: (nodeId: string) => void;
}

/** 型が上位の型・Interface から継承した子ノードの一覧 */
export function InheritedMembers({ result, onSelect }: InheritedMembersProps) {
  const { t } = useI18n();
  return (
    <section className="inherited-members">
      <h3>{t.inheritedMembers}</h3>
      {result === null ? (
        <p className="placeholder">{t.loadingInheritedMembers}</p>
      ) : 'error' in result ? (
        <p className="error-text">{t.failedToLoadInheritedMembers(result.error)}</p>
      ) : result.members.length === 0 ? (
        <p className="placeholder">{t.noInheritedMembers}</p>
      ) : (
        <table aria-label={t.inheritedMembers}>
          <thead>
            <tr>
              <th>BrowseName</th>
              <th>NodeClass</th>
              <th>ReferenceType</th>
              <th>ModellingRule</th>
              <th>{t.inheritedFrom}</th>
            </tr>
          </thead>
          <tbody>
            {result.members.map((member) => (
              <tr key={`${member.declaredBy}:${member.browseName}`}>
                <td title={member.displayName}>
                  {member.nodeId ? (
                    <button
                      type="button"
                      className="link-button"
                      aria-label={t.select(member.browseName)}
                      onClick={() => onSelect(member.nodeId!)}
                    >
                      {member.browseName}
                    </button>
                  ) : (
                    member.browseName
                  )}
                </td>
                <td>{member.nodeClass}</td>
                <td>{member.referenceType}</td>
                <td>{member.modellingRule ?? '—'}</td>
                <td title={member.declaredBy}>{member.declaredByLabel}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </section>
  );
}
