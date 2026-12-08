import { useId } from 'react';
import type { TypeTreeItem } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

/** 型階層の読み込み結果（読み込み中は null） */
export type TypeHierarchyResult = { items: TypeTreeItem[] } | { error: string } | null;

interface TypeHierarchyViewProps {
  result: TypeHierarchyResult;
  selectedNodeId: string | null;
  /** 内容を閲覧している型（参照用 NodeSet の型） */
  viewedNodeId: string | null;
  /** 参照用 NodeSet の型もすべて木に入れるか */
  includeReferences: boolean;
  onIncludeReferences: (include: boolean) => void;
  /** 編集中の NodeSet の型を選ぶ */
  onSelect: (nodeId: string) => void;
  /** 参照用 NodeSet の型の内容を閲覧する */
  onView: (nodeId: string) => void;
}

/** NodeSet の型と、その上位の型の継承関係（HasSubtype）の木 */
export function TypeHierarchyView({
  result,
  selectedNodeId,
  viewedNodeId,
  includeReferences,
  onIncludeReferences,
  onSelect,
  onView,
}: TypeHierarchyViewProps) {
  const id = useId();
  const { t } = useI18n();

  const renderItems = (items: TypeTreeItem[], level: number) =>
    items.map((item) => {
      const current = item.nodeId === (item.local ? selectedNodeId : viewedNodeId);
      return (
        <li key={item.nodeId} role="treeitem" aria-level={level} aria-selected={current}>
          <div className={item.local ? 'type-item' : 'type-item type-external'}>
            {item.nodeClass && <span className="node-class">{item.nodeClass}</span>}
            {item.nodeClass ? (
              <button
                type="button"
                className="tree-label"
                title={item.nodeId}
                aria-label={item.local ? t.select(item.label) : t.viewType(item.label)}
                aria-current={current ? 'true' : undefined}
                onClick={() => (item.local ? onSelect : onView)(item.nodeId)}
              >
                {item.label}
              </button>
            ) : (
              <span className="tree-label" title={item.nodeId}>
                {item.label}
              </span>
            )}
            {item.isAbstract && <span className="type-abstract">{t.abstractMark}</span>}
          </div>
          {item.children.length > 0 && (
            <ul role="group">{renderItems(item.children, level + 1)}</ul>
          )}
        </li>
      );
    });

  return (
    <>
      <div className="type-hierarchy-options">
        <input
          id={`${id}-references`}
          type="checkbox"
          checked={includeReferences}
          onChange={(e) => onIncludeReferences(e.target.checked)}
        />
        <label htmlFor={`${id}-references`}>{t.showReferenceTypes}</label>
      </div>
      {result === null ? (
        <p className="placeholder">{t.loadingTypes}</p>
      ) : 'error' in result ? (
        <p className="error-text">{t.failedToLoadTypes(result.error)}</p>
      ) : result.items.length === 0 ? (
        <p className="placeholder">{t.noTypes}</p>
      ) : (
        <ul role="tree" aria-label={t.typesTab} className="type-hierarchy">
          {renderItems(result.items, 1)}
        </ul>
      )}
    </>
  );
}
