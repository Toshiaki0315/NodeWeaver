import type { UANode } from '../types/nodeset';
import { formatLocalizedText, nodeLabel } from './format';
import { useI18n } from '../i18n/I18nProvider';

interface NodeDetailsProps {
  node: UANode | null;
}

/** 選択ノードの属性と参照一覧 */
export function NodeDetails({ node }: NodeDetailsProps) {
  const { t } = useI18n();
  if (!node) {
    return <p className="placeholder">{t.selectNodePrompt}</p>;
  }

  return (
    <article className="node-details">
      <h2>{nodeLabel(node)}</h2>
      <dl>
        <dt>NodeClass</dt>
        <dd>{node.nodeClass}</dd>
        <dt>NodeId</dt>
        <dd>{node.nodeId}</dd>
        <dt>BrowseName</dt>
        <dd>{node.browseName}</dd>
        <dt>DisplayName</dt>
        <dd>{formatLocalizedText(node.displayName)}</dd>
        {node.description && (
          <>
            <dt>Description</dt>
            <dd>{formatLocalizedText(node.description)}</dd>
          </>
        )}
      </dl>

      <h3>{t.references}</h3>
      {node.references.length === 0 ? (
        <p className="placeholder">{t.noReferences}</p>
      ) : (
        <table aria-label={t.references}>
          <thead>
            <tr>
              <th>ReferenceType</th>
              <th>{t.direction}</th>
              <th>{t.target}</th>
            </tr>
          </thead>
          <tbody>
            {node.references.map((reference, i) => (
              <tr key={i}>
                <td>{reference.referenceType}</td>
                <td>{reference.isForward ? t.forward : t.inverse}</td>
                <td>{reference.target}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </article>
  );
}
