import { useMemo } from 'react';
import { useI18n } from '../i18n/I18nProvider';
import type { NetworkGraph } from '../types/network';
import { nodeClassJa, referenceTypeJa, translationOf } from './translate';

interface NetworkPropertyPanelProps {
  graph: NetworkGraph;
  selectedId: string | null;
  /** 参照の相手を図に表示する */
  onShow: (id: string) => void;
}

/** 選択したノードの属性と、そのノードの参照の一覧 */
export function NetworkPropertyPanel({ graph, selectedId, onShow }: NetworkPropertyPanelProps) {
  const { t, language } = useI18n();
  const byId = useMemo(() => new Map(graph.nodes.map((node) => [node.id, node])), [graph]);
  const node = selectedId === null ? undefined : byId.get(selectedId);
  const japanese = language === 'ja';

  if (!node) {
    return (
      <aside className="network-panel" aria-label={t.network.properties}>
        <h2>{t.network.properties}</h2>
        <p className="placeholder">{t.network.selectHint}</p>
      </aside>
    );
  }

  const [namespace, identifier] = node.id.split('::');
  const translation = japanese ? translationOf(node) : undefined;
  const classJa = japanese ? nodeClassJa(node.nodeClass) : undefined;
  const references = graph.edges.filter(
    (edge) => edge.source === node.id || edge.target === node.id,
  );
  const descriptions = [translation?.description, node.description].filter(Boolean);

  return (
    <aside className="network-panel" aria-label={t.network.properties}>
      <h2>{t.network.properties}</h2>
      <h3>{node.displayName}</h3>
      {translation && <p className="network-panel-ja">{translation.ja}</p>}
      <table className="network-attributes">
        <tbody>
          <tr>
            <th scope="row">NodeId</th>
            <td>{node.nodeId ?? identifier}</td>
          </tr>
          <tr>
            <th scope="row">{t.network.namespace}</th>
            <td>{namespace}</td>
          </tr>
          <tr>
            <th scope="row">BrowseName</th>
            <td>{node.browseName}</td>
          </tr>
          <tr>
            <th scope="row">DisplayName</th>
            <td>{node.displayName}</td>
          </tr>
          <tr>
            <th scope="row">NodeClass</th>
            <td>
              <span className="node-class">{node.nodeClass}</span>
              {classJa && ` ${classJa}`}
            </td>
          </tr>
          <tr>
            <th scope="row">{t.network.origin}</th>
            <td>{node.own ? t.network.ownNode : t.network.referenceNode}</td>
          </tr>
        </tbody>
      </table>

      {descriptions.length > 0 && (
        <>
          <h4>{t.network.description}</h4>
          {descriptions.map((description) => (
            <p key={description} className="network-description">
              {description}
            </p>
          ))}
        </>
      )}

      <h4>{t.network.references}</h4>
      <ul className="network-references">
        {references.length === 0 && <li>{t.network.noReferences}</li>}
        {references.map((edge) => {
          const outgoing = edge.source === node.id;
          const otherId = outgoing ? edge.target : edge.source;
          const other = byId.get(otherId)!.displayName;
          const typeJa = japanese ? referenceTypeJa(edge.referenceType) : undefined;
          return (
            <li key={`${edge.source}|${edge.referenceType}|${edge.target}`}>
              <button type="button" aria-label={t.network.showNode(other)} onClick={() => onShow(otherId)}>
                <span className="network-reference-type">
                  {edge.referenceType}
                  {typeJa && `（${typeJa}）`}
                </span>
                <span className="network-reference-target">{`${outgoing ? '→' : '←'} ${other}`}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </aside>
  );
}
