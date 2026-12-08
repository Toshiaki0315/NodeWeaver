import { useMemo, type ReactNode } from 'react';
import type { Reference, UANode, ValueView } from '../types/nodeset';
import {
  accessLevelLabel,
  eventNotifierLabel,
  formatLocalizedText,
  nodeIdLabel,
  nodeLabel,
  nodeLabels,
  valueRankLabel,
  valueText,
} from './format';
import { useI18n } from '../i18n/I18nProvider';

interface NodeDetailsProps {
  node: UANode | null;
  /** 指定すると参照ごとに削除ボタンを表示する */
  onDeleteReference?: (reference: Reference) => void;
  /** 値を表示できる形（扱えない値は null。XML のまま表示する） */
  value?: ValueView | null;
  /** 名前を表示できるノード（NodeSet のノードと参照用 NodeSet の型） */
  knownNodes?: UANode[];
}

/** 選択ノードの属性と参照一覧 */
export function NodeDetails({ node, onDeleteReference, value, knownNodes }: NodeDetailsProps) {
  const { t } = useI18n();
  const labels = useMemo(() => nodeLabels(knownNodes ?? []), [knownNodes]);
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
        {node.nodeClass === 'Object' && (
          <Field term="EventNotifier">{eventNotifierLabel(node.eventNotifier)}</Field>
        )}
        {node.nodeClass === 'Method' && (
          <Field term="Executable">{String(node.executable)}</Field>
        )}
        <VariableAttributes node={node} value={value} labels={labels} />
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
              {onDeleteReference && <th>{t.actions}</th>}
            </tr>
          </thead>
          <tbody>
            {node.references.map((reference, i) => (
              <tr key={i}>
                <td>{reference.referenceType}</td>
                <td>{reference.isForward ? t.forward : t.inverse}</td>
                <td>{nodeIdLabel(reference.target, labels)}</td>
                {onDeleteReference && (
                  <td>
                    <button
                      type="button"
                      aria-label={t.removeReferenceLabel(reference)}
                      onClick={() => onDeleteReference(reference)}
                    >
                      {t.removeReference}
                    </button>
                  </td>
                )}
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </article>
  );
}

function Field({ term, children }: { term: string; children: ReactNode }) {
  return (
    <>
      <dt>{term}</dt>
      <dd>{children}</dd>
    </>
  );
}

/** Variable / VariableType 固有の属性（それ以外のノードでは何も表示しない） */
function VariableAttributes({
  node,
  value,
  labels,
}: {
  node: UANode;
  value?: ValueView | null;
  labels: ReadonlyMap<string, string>;
}) {
  if (node.nodeClass !== 'Variable' && node.nodeClass !== 'VariableType') {
    return null;
  }
  return (
    <>
      <Field term="DataType">{nodeIdLabel(node.dataType, labels)}</Field>
      <Field term="ValueRank">{valueRankLabel(node.valueRank)}</Field>
      {node.arrayDimensions && <Field term="ArrayDimensions">{node.arrayDimensions}</Field>}
      {node.nodeClass === 'Variable' ? (
        <>
          <Field term="AccessLevel">{accessLevelLabel(node.accessLevel)}</Field>
          <Field term="UserAccessLevel">{accessLevelLabel(node.userAccessLevel)}</Field>
          <Field term="Historizing">{String(node.historizing)}</Field>
        </>
      ) : (
        <Field term="IsAbstract">{String(node.isAbstract)}</Field>
      )}
      {node.value !== undefined && (
        <Field term="Value">
          {valueText(value) ?? <code className="raw-value">{node.value}</code>}
        </Field>
      )}
    </>
  );
}
