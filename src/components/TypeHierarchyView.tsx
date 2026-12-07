import type { TypeTreeItem } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

/** 型階層の読み込み結果（読み込み中は null） */
export type TypeHierarchyResult = { items: TypeTreeItem[] } | { error: string } | null;

interface TypeHierarchyViewProps {
  result: TypeHierarchyResult;
  selectedNodeId: string | null;
  /** 編集中の NodeSet の型を選ぶ */
  onSelect: (nodeId: string) => void;
}

/** NodeSet の型と、その上位の型の継承関係（HasSubtype）の木 */
export function TypeHierarchyView({ result, selectedNodeId, onSelect }: TypeHierarchyViewProps) {
  const { t } = useI18n();
  if (result === null) {
    return <p className="placeholder">{t.loadingTypes}</p>;
  }
  if ('error' in result) {
    return <p className="error-text">{t.failedToLoadTypes(result.error)}</p>;
  }
  if (result.items.length === 0) {
    return <p className="placeholder">{t.noTypes}</p>;
  }

  const renderItems = (items: TypeTreeItem[], level: number) =>
    items.map((item) => (
      <li
        key={item.nodeId}
        role="treeitem"
        aria-level={level}
        aria-selected={item.nodeId === selectedNodeId}
      >
        <div className={item.local ? 'type-item' : 'type-item type-external'}>
          {item.nodeClass && <span className="node-class">{item.nodeClass}</span>}
          {item.local ? (
            <button
              type="button"
              className="tree-label"
              title={item.nodeId}
              aria-label={t.select(item.label)}
              aria-current={item.nodeId === selectedNodeId ? 'true' : undefined}
              onClick={() => onSelect(item.nodeId)}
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
        {item.children.length > 0 && <ul role="group">{renderItems(item.children, level + 1)}</ul>}
      </li>
    ));

  return (
    <ul role="tree" aria-label={t.typesTab} className="type-hierarchy">
      {renderItems(result.items, 1)}
    </ul>
  );
}
