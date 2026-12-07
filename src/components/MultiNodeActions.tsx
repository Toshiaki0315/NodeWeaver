import { useId } from 'react';
import type { UANode } from '../types/nodeset';
import { nodeLabel } from './format';
import { MOVABLE_CLASSES, MoveNodeForm, type NewParent } from './MoveNodeForm';
import { RenumberForm } from './NodeIdForms';
import { useI18n } from '../i18n/I18nProvider';

interface MultiNodeActionsProps {
  /** 選んだノード（2 つ以上） */
  nodes: UANode[];
  /** NodeSet のノード（移動先の親の候補にする） */
  parentCandidates: UANode[];
  onDelete: () => void;
  onDuplicate: () => void;
  onMove: (parent: NewParent) => void;
  /** 選んだノードを子孫ごと、`first` から順に番号を振り直す */
  onRenumber: (first: string) => void;
}

/** ツリーで複数のノードを選んだときの、まとめての複製・移動・削除 */
export function MultiNodeActions({
  nodes,
  parentCandidates,
  onDelete,
  onDuplicate,
  onMove,
  onRenumber,
}: MultiNodeActionsProps) {
  const id = useId();
  const { t } = useI18n();
  const count = nodes.length;
  const canMove = nodes.every((node) => MOVABLE_CLASSES.includes(node.nodeClass));

  return (
    <div className="multi-node-actions">
      <h2 id={`${id}-title`}>{t.selectedNodes(count)}</h2>
      <p className="dialog-help">{t.multiSelectHint}</p>
      <ul className="selected-nodes" aria-labelledby={`${id}-title`}>
        {nodes.map((node) => (
          <li key={node.nodeId}>
            <span className="node-class">{node.nodeClass}</span>
            {nodeLabel(node)}
          </li>
        ))}
      </ul>
      <div className="node-actions">
        {canMove ? (
          <MoveNodeForm
            title={t.moveNodes(count)}
            parentCandidates={parentCandidates}
            movingIds={nodes.map((node) => node.nodeId)}
            onMove={onMove}
          />
        ) : (
          <p className="placeholder">{t.cannotMoveSelection}</p>
        )}
        <RenumberForm count={count} onRenumber={onRenumber} />
        <div className="node-buttons">
          <button type="button" title="⌘D" aria-keyshortcuts="Meta+D" onClick={onDuplicate}>
            {t.duplicateNodes(count)}
          </button>
          <button
            type="button"
            className="danger"
            title="⌫"
            aria-keyshortcuts="Delete"
            onClick={onDelete}
          >
            {t.deleteNodes(count)}
          </button>
        </div>
      </div>
    </div>
  );
}
