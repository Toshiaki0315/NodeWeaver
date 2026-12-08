import { useCallback, useEffect, useState } from 'react';
import type { XYPosition } from '@xyflow/react';
import { LANGUAGE_STORAGE_KEY, useI18n } from '../i18n/I18nProvider';
import { describeError, type Localized } from '../i18n/describeError';
import { isLanguage } from '../i18n/messages';
import { listenWhileMounted } from '../services/listenWhileMounted';
import { confirm, getNetworkGraph, onWindowFocus } from '../services/tauriClient';
import { NetworkLegend } from './NetworkLegend';
import { NetworkPropertyPanel } from './NetworkPropertyPanel';
import { NetworkSearchBox } from './NetworkSearchBox';
import { NetworkView } from './NetworkView';
import {
  collapseAll,
  expandAll,
  expandAllSize,
  moveNode,
  openGraph,
  relayout,
  revealNode,
  toggleNode,
  type NetworkState,
} from './state';
import './network.css';

/** すべて展開したときに見えるノードがこれより多ければ、先に確かめる */
const EXPAND_CONFIRM_LIMIT = 1000;

/** ネットワーク図のウインドウ。開いている NodeSet と参照用 NodeSet のノードを、折り畳める図で見せる */
export function NetworkApp() {
  const { t, setLanguage } = useI18n();
  const [state, setState] = useState<NetworkState | null>(null);
  const [error, setError] = useState<Localized | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [focus, setFocus] = useState<{ id: string; count: number } | null>(null);

  /** 図のデータを読み込む。読み込み直しでは、展開と位置を引き継ぐ */
  const load = useCallback(async () => {
    try {
      const graph = await getNetworkGraph();
      setState((previous) => openGraph(graph, previous ?? undefined));
      setError(null);
    } catch (err) {
      setError(() => describeError(err));
    }
  }, []);

  // メインウインドウで編集して戻ってきたら、図に反映する
  useEffect(() => {
    void load();
    return listenWhileMounted(onWindowFocus(() => void load()));
  }, [load]);

  // メインウインドウで選んだ表示言語に合わせる
  useEffect(() => {
    const onStorage = (event: StorageEvent) => {
      if (event.key === LANGUAGE_STORAGE_KEY && isLanguage(event.newValue)) {
        setLanguage(event.newValue);
      }
    };
    window.addEventListener('storage', onStorage);
    return () => window.removeEventListener('storage', onStorage);
  }, [setLanguage]);

  const update = (change: (current: NetworkState) => NetworkState) =>
    setState((current) => current && change(current));

  const handleNodeClick = (id: string) => {
    setSelectedId(id);
    update((current) => toggleNode(current, id));
  };

  /** ノードを表示して選び、画面の中央に出す */
  const handleShow = (id: string) => {
    update((current) => revealNode(current, id));
    setSelectedId(id);
    setFocus((previous) => ({ id, count: (previous?.count ?? 0) + 1 }));
  };

  const handleExpandAll = async (current: NetworkState) => {
    const size = expandAllSize(current.graph);
    if (size > EXPAND_CONFIRM_LIMIT && !(await confirm(t.network.expandAllDialog(size)))) {
      return;
    }
    update(expandAll);
  };

  const handleMove = (id: string, position: XYPosition) =>
    update((current) => moveNode(current, id, position));

  return (
    <div className="network-app">
      <header className="network-toolbar">
        <h1>{t.network.title}</h1>
        {state && (
          <>
            <NetworkSearchBox graph={state.graph} onChoose={handleShow} />
            <span className="network-summary">
              {t.network.summary(state.visible.size, state.graph.nodes.length)}
            </span>
          </>
        )}
        <div className="network-buttons">
          <button
            type="button"
            disabled={!state}
            onClick={() => state && void handleExpandAll(state)}
          >
            {t.network.expandAll}
          </button>
          <button type="button" disabled={!state} onClick={() => update(collapseAll)}>
            {t.network.collapseAll}
          </button>
          <button type="button" disabled={!state} onClick={() => update(relayout)}>
            {t.network.relayout}
          </button>
          <button type="button" onClick={() => void load()}>
            {t.network.reload}
          </button>
        </div>
      </header>
      {error && (
        <p className="error-text network-error" role="alert">
          {error(t)}
        </p>
      )}
      {state && state.graph.unresolved > 0 && (
        <p className="network-unresolved">{t.network.unresolved(state.graph.unresolved)}</p>
      )}
      {state ? (
        <div className="network-body">
          <div className="network-canvas">
            <NetworkView
              state={state}
              selectedId={selectedId}
              focus={focus}
              onNodeClick={handleNodeClick}
              onPaneClick={() => setSelectedId(null)}
              onMove={handleMove}
            />
          </div>
          <div className="network-side">
            <NetworkPropertyPanel
              graph={state.graph}
              selectedId={selectedId}
              onShow={handleShow}
            />
            <NetworkLegend />
          </div>
        </div>
      ) : (
        !error && <p className="placeholder network-loading">{t.network.loading}</p>
      )}
    </div>
  );
}
