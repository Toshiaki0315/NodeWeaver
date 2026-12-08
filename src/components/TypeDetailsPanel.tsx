import { useId } from 'react';
import type { TypeDetails } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

/** 型の内容の読み込み結果（読み込み中は null） */
export type TypeDetailsResult = { details: TypeDetails } | { error: string } | null;

interface TypeDetailsPanelProps {
  result: TypeDetailsResult;
  onClose: () => void;
}

/** 型（参照用 NodeSet の型など）の属性と、継承したものを含む子ノードの一覧。閲覧だけで編集はしない */
export function TypeDetailsPanel({ result, onClose }: TypeDetailsPanelProps) {
  const id = useId();
  const { t } = useI18n();
  const close = (
    <button type="button" onClick={onClose}>
      {t.close}
    </button>
  );
  if (result === null || 'error' in result) {
    return (
      <section className="type-details">
        {result === null ? (
          <p className="placeholder">{t.loadingType}</p>
        ) : (
          <p className="error-text">{t.failedToLoadType(result.error)}</p>
        )}
        {close}
      </section>
    );
  }
  const { details } = result;
  return (
    <section className="type-details" aria-labelledby={`${id}-heading`}>
      <h2 id={`${id}-heading`}>{details.label}</h2>
      {!details.local && <p className="placeholder">{t.referenceTypeReadOnly}</p>}
      <dl>
        <dt>NodeId</dt>
        <dd>{details.nodeId}</dd>
        <dt>BrowseName</dt>
        <dd>{details.browseName}</dd>
        <dt>NodeClass</dt>
        <dd>
          {details.isAbstract ? `${details.nodeClass} (${t.abstractMark})` : details.nodeClass}
        </dd>
        {details.supertype && (
          <>
            <dt>{t.supertype}</dt>
            <dd>{details.supertype}</dd>
          </>
        )}
        {details.description && (
          <>
            <dt>Description</dt>
            <dd>{details.description}</dd>
          </>
        )}
      </dl>
      <h3>{t.typeMembers}</h3>
      {details.members.length === 0 ? (
        <p className="placeholder">{t.noTypeMembers}</p>
      ) : (
        <table aria-label={t.typeMembers}>
          <thead>
            <tr>
              <th>BrowseName</th>
              <th>NodeClass</th>
              <th>ReferenceType</th>
              <th>ModellingRule</th>
              <th>{t.declaredBy}</th>
            </tr>
          </thead>
          <tbody>
            {details.members.map((member) => (
              <tr key={`${member.declaredBy}:${member.browseName}`}>
                <td title={member.displayName}>{member.browseName}</td>
                <td>{member.nodeClass}</td>
                <td>{member.referenceType}</td>
                <td>{member.modellingRule ?? '—'}</td>
                <td title={member.declaredBy}>{member.declaredByLabel}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {close}
    </section>
  );
}
