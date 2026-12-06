import type { UANode } from '../types/nodeset';
import { formatLocalizedText, nodeLabel } from './format';

interface NodeDetailsProps {
  node: UANode | null;
}

/** 選択ノードの属性と参照一覧 */
export function NodeDetails({ node }: NodeDetailsProps) {
  if (!node) {
    return <p className="placeholder">Select a node to see its attributes</p>;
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

      <h3>References</h3>
      {node.references.length === 0 ? (
        <p className="placeholder">No references</p>
      ) : (
        <table aria-label="References">
          <thead>
            <tr>
              <th>ReferenceType</th>
              <th>Direction</th>
              <th>Target</th>
            </tr>
          </thead>
          <tbody>
            {node.references.map((reference, i) => (
              <tr key={i}>
                <td>{reference.referenceType}</td>
                <td>{reference.isForward ? 'Forward' : 'Inverse'}</td>
                <td>{reference.target}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </article>
  );
}
