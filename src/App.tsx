import { useCallback, useEffect, useRef, useState } from 'react';
import { NodeActions, type NewChild, type NodeAttributesUpdate } from './components/NodeActions';
import { NodeDetails } from './components/NodeDetails';
import { NodeTree } from './components/NodeTree';
import { ReferenceGraphView } from './components/ReferenceGraphView';
import { nodeLabel } from './components/format';
import {
  applyEdit,
  confirmCloseWithUnsavedChanges,
  confirmDataLoss,
  confirmDeletion,
  confirmDiscardChanges,
  getReferenceGraph,
  onCloseRequested,
  openNodeSet,
  pickNodeSetFile,
  pickSavePath,
  redo,
  saveNodeSet,
  saveNodeSetAs,
  undo,
} from './services/tauriClient';
import type { EditorView, ReferenceGraph, UANode } from './types/nodeset';

interface OpenedFile {
  path: string;
  fileName: string;
  /** ファイルを開くたびに増え、ツリーの展開状態をリセットするキーに使う */
  revision: number;
}

type DetailsTab = 'attributes' | 'graph';

/** どの選択・どの版の View に対するグラフ取得結果か（古い応答を捨てるためのキー付き） */
interface GraphResult {
  key: string;
  graph?: ReferenceGraph;
  error?: string;
}

function baseName(path: string): string {
  return path.slice(Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1);
}

function errorMessage(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

/** テキスト入力欄（フォーム要素・編集可能領域）の中か */
function isTextInput(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    target.closest('input, textarea, select, [contenteditable="true"]') !== null
  );
}

export function App() {
  const [file, setFile] = useState<OpenedFile | null>(null);
  const [view, setView] = useState<EditorView | null>(null);
  /** View が更新されるたびに増え、編集フォームを最新の値で作り直すキーに使う */
  const [viewVersion, setViewVersion] = useState(0);
  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);
  const [status, setStatus] = useState('Ready');
  const [error, setError] = useState<string | null>(null);
  const [detailsTab, setDetailsTab] = useState<DetailsTab>('attributes');
  const [graphResult, setGraphResult] = useState<GraphResult | null>(null);

  const showView = useCallback((next: EditorView) => {
    setView(next);
    setViewVersion((version) => version + 1);
    if (next.focusNodeId) {
      setSelectedNodeId(next.focusNodeId);
    }
    setError(null);
  }, []);

  /** 編集系の操作を実行する。`null` を返した場合（キャンセル）は何もしない */
  const runEdit = useCallback(
    async (action: () => Promise<EditorView | null>) => {
      try {
        const next = await action();
        if (next) {
          showView(next);
        }
      } catch (err) {
        setError(errorMessage(err));
      }
    },
    [showView],
  );

  const handleOpen = async () => {
    let fileName: string | null = null;
    try {
      if (file && view?.dirty && !(await confirmDiscardChanges(file.fileName))) {
        return;
      }
      const path = await pickNodeSetFile();
      if (path === null) {
        return;
      }
      const name = baseName(path);
      fileName = name;
      setStatus(`Loading ${name}…`);
      const next = await openNodeSet(path);
      setFile((previous) => ({
        path,
        fileName: name,
        revision: (previous?.revision ?? 0) + 1,
      }));
      showView(next);
      setSelectedNodeId(null);
      setStatus(`Loaded ${next.overview.nodes.length} nodes from ${name}`);
    } catch (err) {
      const message = errorMessage(err);
      setError(fileName ? `Failed to open ${fileName}: ${message}` : message);
      setStatus('Ready');
    }
  };

  const canUndo = view?.canUndo ?? false;
  const canRedo = view?.canRedo ?? false;
  const canSave = view?.dirty ?? false;
  const canSaveAs = file !== null && view !== null;
  const handleUndo = useCallback(() => runEdit(undo), [runEdit]);
  const handleRedo = useCallback(() => runEdit(redo), [runEdit]);

  /**
   * 保存する。内容は変わらないため View の版は進めず、編集フォームの入力途中の値を残す。
   * 読み込み時に取り込めなかった内容がある場合は、失われることを確認してから保存する
   */
  const handleSave = useCallback(
    async (asNewFile: boolean) => {
      const droppedContent = view?.droppedContent ?? [];
      try {
        const path = asNewFile ? await pickSavePath(file?.path) : file?.path;
        if (!path) {
          return;
        }
        if (droppedContent.length > 0 && !(await confirmDataLoss(droppedContent))) {
          return;
        }
        const next = asNewFile ? await saveNodeSetAs(path) : await saveNodeSet();
        const name = baseName(path);
        setView(next);
        setFile((previous) => previous && { ...previous, path, fileName: name });
        setError(null);
        setStatus(`Saved ${name}`);
      } catch (err) {
        setError(errorMessage(err));
      }
    },
    [file?.path, view?.droppedContent],
  );

  /** クローズ要求のハンドラは一度だけ登録し、最新の未保存状態はここから読む */
  const unsavedFileName = useRef<string | null>(null);
  useEffect(() => {
    unsavedFileName.current = canSave && file ? file.fileName : null;
  }, [canSave, file]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    onCloseRequested(async () => {
      const fileName = unsavedFileName.current;
      return fileName === null || confirmCloseWithUnsavedChanges(fileName);
    }).then(
      (stop) => {
        if (disposed) {
          stop();
        } else {
          unlisten = stop;
        }
      },
      // Tauri 外（ブラウザでの表示確認など）では登録できないが、編集機能はそのまま使える
      () => {},
    );
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey)) {
        return;
      }
      const key = event.key.toLowerCase();
      if (key === 's') {
        event.preventDefault();
        if (event.shiftKey) {
          if (canSaveAs) {
            void handleSave(true);
          }
        } else if (canSave) {
          void handleSave(false);
        }
        return;
      }
      // テキスト入力中の取り消しはブラウザ標準に任せる
      if (key !== 'z' || isTextInput(event.target)) {
        return;
      }
      event.preventDefault();
      if (event.shiftKey) {
        if (canRedo) {
          void handleRedo();
        }
      } else if (canUndo) {
        void handleUndo();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [canUndo, canRedo, canSave, canSaveAs, handleUndo, handleRedo, handleSave]);

  const nodes = view?.overview.nodes ?? [];
  const selectedIndex = nodes.findIndex((node) => node.nodeId === selectedNodeId);
  const selectedNode = selectedIndex >= 0 ? nodes[selectedIndex] : null;
  const issues = view?.overview.issues ?? [];
  const graphNodeId = selectedNode?.nodeId ?? null;
  const graphKey = `${graphNodeId}:${viewVersion}`;

  useEffect(() => {
    if (detailsTab !== 'graph' || graphNodeId === null) {
      return;
    }
    let current = true;
    getReferenceGraph(graphNodeId).then(
      (graph) => {
        if (current) {
          setGraphResult({ key: graphKey, graph });
        }
      },
      (err: unknown) => {
        if (current) {
          setGraphResult({ key: graphKey, error: errorMessage(err) });
        }
      },
    );
    return () => {
      current = false;
    };
  }, [detailsTab, graphNodeId, graphKey]);

  const handleUpdate = (node: UANode, update: NodeAttributesUpdate) =>
    runEdit(() => applyEdit({ type: 'updateNode', nodeId: node.nodeId, ...update }));

  const handleAddChild = (node: UANode, { nodeClass, browseName, referenceType }: NewChild) =>
    runEdit(() =>
      applyEdit({
        type: 'addNode',
        nodeClass,
        browseName,
        parent: { nodeId: node.nodeId, referenceType },
      }),
    );

  const handleDelete = (node: UANode) =>
    runEdit(async () =>
      (await confirmDeletion(nodeLabel(node)))
        ? applyEdit({ type: 'deleteNode', nodeId: node.nodeId })
        : null,
    );

  return (
    <div className="app">
      <header className="toolbar">
        <h1>NodeWeaver</h1>
        <button type="button" onClick={handleOpen}>
          Open NodeSet…
        </button>
        <button type="button" onClick={() => handleSave(false)} disabled={!canSave}>
          Save
        </button>
        <button type="button" onClick={() => handleSave(true)} disabled={!canSaveAs}>
          Save As…
        </button>
        <button type="button" onClick={handleUndo} disabled={!canUndo}>
          Undo
        </button>
        <button type="button" onClick={handleRedo} disabled={!canRedo}>
          Redo
        </button>
        {file && (
          <span className="file-name" data-testid="file-name">
            {file.fileName}
            {canSave && (
              <span
                className="dirty-indicator"
                role="img"
                aria-label="Unsaved changes"
                title="Unsaved changes"
              >
                ●
              </span>
            )}
          </span>
        )}
        <span className="status" data-testid="status-text">
          {status}
        </span>
      </header>

      {error && (
        <div role="alert" className="error-banner">
          {error}
        </div>
      )}

      {file && view ? (
        <main className="workspace">
          <nav className="tree-pane">
            <NodeTree
              key={file.revision}
              nodes={nodes}
              tree={view.overview.tree}
              selectedIndex={selectedNode ? selectedIndex : null}
              onSelect={(index) => setSelectedNodeId(nodes[index].nodeId)}
            />
          </nav>
          <section className="details-pane">
            {selectedNode ? (
              <>
                <div role="tablist" className="tabs" aria-label="Node views">
                  {(
                    [
                      ['attributes', 'Attributes'],
                      ['graph', 'Graph'],
                    ] as const
                  ).map(([tab, label]) => (
                    <button
                      key={tab}
                      type="button"
                      role="tab"
                      aria-selected={detailsTab === tab}
                      onClick={() => setDetailsTab(tab)}
                    >
                      {label}
                    </button>
                  ))}
                </div>
                {detailsTab === 'attributes' ? (
                  <div role="tabpanel" aria-label="Attributes">
                    <NodeDetails node={selectedNode} />
                    <NodeActions
                      key={`${selectedNode.nodeId}:${viewVersion}`}
                      node={selectedNode}
                      onUpdate={(update) => handleUpdate(selectedNode, update)}
                      onAddChild={(child) => handleAddChild(selectedNode, child)}
                      onDelete={() => handleDelete(selectedNode)}
                    />
                  </div>
                ) : (
                  <div role="tabpanel" aria-label="Graph" className="graph-panel">
                    {graphResult?.key !== graphKey ? (
                      <p className="placeholder">Loading graph…</p>
                    ) : graphResult.graph ? (
                      <ReferenceGraphView
                        graph={graphResult.graph}
                        onSelectNode={setSelectedNodeId}
                      />
                    ) : (
                      <p className="error-text">Failed to load graph: {graphResult.error}</p>
                    )}
                  </div>
                )}
              </>
            ) : (
              <NodeDetails node={null} />
            )}
          </section>
        </main>
      ) : (
        <main className="empty-state">
          <p>Open a NodeSet2.xml file to get started</p>
        </main>
      )}

      {issues.length > 0 && (
        <section className="issues-pane" aria-label={`Validation issues (${issues.length})`}>
          <h2>Validation issues ({issues.length})</h2>
          <ul>
            {issues.map((issue, i) => (
              <li key={i}>{issue.message}</li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}

export default App;
