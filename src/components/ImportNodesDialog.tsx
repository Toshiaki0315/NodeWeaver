import { useId, useState, type FormEvent, type KeyboardEvent } from 'react';
import type { ImportSource, NodeClass, UANode } from '../types/nodeset';
import { NodeTree } from './NodeTree';
import type { NewParent } from './MoveNodeForm';
import { nodeLabel } from './format';
import { useI18n } from '../i18n/I18nProvider';

/** 子を持てるノードクラス（取り込み先の親の候補） */
const PARENT_CLASSES: NodeClass[] = ['Object', 'Variable', 'ObjectType', 'VariableType'];

/** 親 → 子の参照型の候補 */
const IMPORT_REFERENCE_TYPES = ['Organizes', 'HasComponent', 'HasProperty', 'HasOrderedComponent'];

interface ImportNodesDialogProps {
  /** 取り込み元の NodeSet（まだ選んでいなければ null） */
  source: ImportSource | null;
  /** 編集中の NodeSet のノード（取り込み先の親の候補にする） */
  parentCandidates: UANode[];
  /** 前回の操作に失敗した理由 */
  error?: string;
  /** 取り込み元の NodeSet を選ぶ */
  onPickSource: () => void;
  /** 選んだノードを子孫ごと取り込む（親が null なら既定の場所に置く） */
  onImport: (nodeIds: string[], parent: NewParent | null) => void;
  onClose: () => void;
}

/** 別の NodeSet からノードを選び、子孫ごと取り込むダイアログ */
export function ImportNodesDialog({
  source,
  parentCandidates,
  error,
  onPickSource,
  onImport,
  onClose,
}: ImportNodesDialogProps) {
  const id = useId();
  const { t } = useI18n();
  const [selected, setSelected] = useState<number[]>([]);
  const [parent, setParent] = useState('');
  const [referenceType, setReferenceType] = useState(IMPORT_REFERENCE_TYPES[0]);
  const parents = parentCandidates.filter((candidate) =>
    PARENT_CLASSES.includes(candidate.nodeClass),
  );
  // 取り込み元を選び直すと、前の選択は意味を持たない
  const [shownSource, setShownSource] = useState(source);
  if (shownSource !== source) {
    setShownSource(source);
    setSelected([]);
  }
  const canImport = source !== null && selected.length > 0;

  const handleKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      onClose();
    }
  };

  const handleImport = (event: FormEvent) => {
    event.preventDefault();
    if (!source || !canImport) {
      return;
    }
    const nodeIds = selected.map((index) => source.nodes[index].nodeId);
    const trimmed = parent.trim();
    onImport(nodeIds, trimmed === '' ? null : { parent: trimmed, referenceType });
  };

  return (
    <div className="dialog-backdrop">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={`${id}-title`}
        className="dialog import-dialog"
        onKeyDown={handleKeyDown}
      >
        <h2 id={`${id}-title`}>{t.importNodesTitle}</h2>
        <p className="dialog-help">{t.importNodesHelp}</p>
        <div className="import-source">
          <button type="button" onClick={onPickSource}>
            {t.chooseImportSource}
          </button>
          <span className={source ? 'import-source-name' : 'placeholder'}>
            {source ? source.name : t.noImportSource}
          </span>
        </div>
        <form onSubmit={handleImport}>
          {source && (
            <div className="import-tree">
              <NodeTree
                key={source.name}
                nodes={source.nodes}
                tree={source.tree}
                selectedIndex={selected.length > 0 ? selected[selected.length - 1] : null}
                selectedIndexes={selected}
                onSelect={(index) => setSelected([index])}
                onSelectMany={setSelected}
              />
              <p className="import-selection" aria-live="polite">
                {selected.length > 0 && t.selectedNodes(selected.length)}
              </p>
            </div>
          )}
          <div className="import-parent">
            <label htmlFor={`${id}-parent`}>{t.importParent}</label>
            <input
              id={`${id}-parent`}
              list={`${id}-parents`}
              value={parent}
              placeholder={t.importParentPlaceholder}
              onChange={(e) => setParent(e.target.value)}
            />
            <datalist id={`${id}-parents`}>
              <option value="i=85" label="Objects" />
              {parents.map((candidate, i) => (
                <option
                  key={`${i}:${candidate.nodeId}`}
                  value={candidate.nodeId}
                  label={nodeLabel(candidate)}
                />
              ))}
            </datalist>
            <label htmlFor={`${id}-reference`}>ReferenceType</label>
            <select
              id={`${id}-reference`}
              value={referenceType}
              onChange={(e) => setReferenceType(e.target.value)}
            >
              {IMPORT_REFERENCE_TYPES.map((type) => (
                <option key={type}>{type}</option>
              ))}
            </select>
          </div>
          {error && (
            <p role="alert" className="error-text">
              {error}
            </p>
          )}
          <div className="dialog-buttons">
            <button type="submit" disabled={!canImport}>
              {t.importButton}
            </button>
            <button type="button" onClick={onClose}>
              {t.close}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
