import { useEffect, useState } from 'react';
import type { TreeItem, UANode } from '../types/nodeset';
import { nodeLabel } from './format';
import { useI18n } from '../i18n/I18nProvider';

interface NodeTreeProps {
  nodes: UANode[];
  tree: TreeItem[];
  selectedIndex: number | null;
  onSelect: (index: number) => void;
}

/** `target` までの index の経路（見つからなければ空配列） */
function pathTo(items: TreeItem[], target: number): number[] {
  for (const item of items) {
    if (item.index === target) {
      return [item.index];
    }
    const rest = pathTo(item.children, target);
    if (rest.length > 0) {
      return [item.index, ...rest];
    }
  }
  return [];
}

/** 階層参照に基づくノードツリー。ルートのみ初期展開し、選択ノードの祖先は自動で展開する。 */
export function NodeTree({ nodes, tree, selectedIndex, onSelect }: NodeTreeProps) {
  const { t } = useI18n();
  const [expanded, setExpanded] = useState<ReadonlySet<number>>(
    () => new Set(tree.map((item) => item.index)),
  );

  useEffect(() => {
    if (selectedIndex === null) {
      return;
    }
    const ancestors = pathTo(tree, selectedIndex).slice(0, -1);
    setExpanded((current) =>
      ancestors.every((index) => current.has(index))
        ? current
        : new Set([...current, ...ancestors]),
    );
  }, [selectedIndex, tree]);

  if (tree.length === 0) {
    return <p className="placeholder">{t.noNodes}</p>;
  }

  const toggle = (index: number) => {
    setExpanded((current) => {
      const next = new Set(current);
      if (!next.delete(index)) {
        next.add(index);
      }
      return next;
    });
  };

  const renderItem = (item: TreeItem, level: number) => {
    const node = nodes[item.index];
    const label = nodeLabel(node);
    const hasChildren = item.children.length > 0;
    const isExpanded = expanded.has(item.index);

    return (
      <li
        key={item.index}
        role="treeitem"
        aria-label={label}
        aria-level={level}
        aria-selected={selectedIndex === item.index}
        aria-expanded={hasChildren ? isExpanded : undefined}
      >
        <div className="tree-row" style={{ paddingLeft: `${(level - 1) * 16}px` }}>
          {hasChildren ? (
            <button
              type="button"
              className="tree-toggle"
              aria-label={isExpanded ? t.collapse(label) : t.expand(label)}
              onClick={() => toggle(item.index)}
            >
              {isExpanded ? '▾' : '▸'}
            </button>
          ) : (
            <span className="tree-toggle" aria-hidden="true" />
          )}
          <button
            type="button"
            className="tree-label"
            aria-label={t.select(label)}
            onClick={() => onSelect(item.index)}
          >
            <span className="node-class">{node.nodeClass}</span>
            {label}
          </button>
        </div>
        {hasChildren && isExpanded && (
          <ul role="group">{item.children.map((child) => renderItem(child, level + 1))}</ul>
        )}
      </li>
    );
  };

  return (
    <ul role="tree" aria-label={t.nodes} className="node-tree">
      {tree.map((item) => renderItem(item, 1))}
    </ul>
  );
}
