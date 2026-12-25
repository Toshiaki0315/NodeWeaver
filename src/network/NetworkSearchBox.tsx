import { useMemo, useState } from 'react';
import { useI18n } from '../i18n/I18nProvider';
import type { NetworkGraph, NetworkNode } from '../types/network';
import { isImeKey } from '../shortcuts';
import { translationOf } from './translate';

const MIN_QUERY = 2;
const MAX_RESULTS = 20;

interface NetworkSearchBoxProps {
  graph: NetworkGraph;
  /** 候補が選ばれた */
  onChoose: (id: string) => void;
}

/** 名前・NodeId（日本語表示では日本語名も）の部分一致でノードを探す。名前空間 URI は対象にしない */
export function NetworkSearchBox({ graph, onChoose }: NetworkSearchBoxProps) {
  const { t, language } = useI18n();
  const [query, setQuery] = useState('');
  const [open, setOpen] = useState(false);
  const japaneseOf = (node: NetworkNode) =>
    language === 'ja' ? translationOf(node)?.ja : undefined;

  const text = query.trim().toLowerCase();
  const matches = useMemo(() => {
    if (text.length < MIN_QUERY) return [];
    const found: NetworkNode[] = [];
    for (const node of graph.nodes) {
      const ja = language === 'ja' ? translationOf(node)?.ja : undefined;
      const identifier = node.id.slice(node.id.indexOf('::') + 2);
      const fields = [node.browseName, node.displayName, identifier, node.nodeId, ja];
      if (fields.some((field) => field?.toLowerCase().includes(text))) {
        found.push(node);
        if (found.length >= MAX_RESULTS) break;
      }
    }
    return found;
  }, [graph, language, text]);

  const choose = (node: NetworkNode) => {
    onChoose(node.id);
    setOpen(false);
  };

  return (
    <div className="network-search" role="search">
      <input
        type="search"
        aria-label={t.network.search}
        placeholder={t.network.searchPlaceholder}
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          setOpen(true);
        }}
        onFocus={() => setOpen(true)}
        onBlur={() => setOpen(false)}
        onKeyDown={(event) => {
          if (isImeKey(event.nativeEvent)) return;
          if (event.key === 'Enter' && matches.length > 0) choose(matches[0]);
          if (event.key === 'Escape') setOpen(false);
        }}
      />
      {open && text.length >= MIN_QUERY && (
        <ul className="network-search-results" role="listbox" aria-label={t.network.search}>
          {matches.length === 0 && <li className="network-no-match">{t.network.noMatch}</li>}
          {matches.map((node) => {
            const ja = japaneseOf(node);
            return (
              // 入力欄がフォーカスを失う前に選べるよう、mousedown で選ぶ
              <li
                key={node.id}
                role="option"
                aria-selected={false}
                title={node.nodeId ?? node.id}
                onMouseDown={(event) => {
                  event.preventDefault();
                  choose(node);
                }}
              >
                <span className="node-class">{node.nodeClass}</span>
                <span className="network-match-name">
                  {node.displayName}
                  {ja && `（${ja}）`}
                </span>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
