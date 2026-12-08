import { screen, fireEvent, within } from '@testing-library/react';
import { describe, it, expect, vi } from 'vitest';
import { renderInEnglish, renderInJapanese } from './i18n';
import { TypeHierarchyView, type TypeHierarchyResult } from '../components/TypeHierarchyView';
import type { TypeTreeItem } from '../types/nodeset';

const items: TypeTreeItem[] = [
  {
    nodeId: 'i=58',
    label: 'BaseObjectType',
    local: false,
    isAbstract: false,
    children: [
      {
        nodeId: 'ns=2;i=1002',
        label: 'DeviceType',
        nodeClass: 'ObjectType',
        local: false,
        isAbstract: true,
        children: [
          {
            nodeId: 'ns=1;i=3000',
            label: 'BoilerType',
            nodeClass: 'ObjectType',
            local: true,
            isAbstract: false,
            children: [],
          },
        ],
      },
    ],
  },
];

function renderView(result: TypeHierarchyResult = { items }, includeReferences = false) {
  const handlers = { onSelect: vi.fn(), onView: vi.fn(), onIncludeReferences: vi.fn() };
  renderInEnglish(
    <TypeHierarchyView
      result={result}
      selectedNodeId={null}
      viewedNodeId="ns=2;i=1002"
      includeReferences={includeReferences}
      {...handlers}
    />,
  );
  return handlers;
}

describe('TypeHierarchyView', () => {
  it('selects types of the NodeSet and views types of reference NodeSets', () => {
    const { onSelect, onView } = renderView();
    const tree = screen.getByRole('tree', { name: 'Type hierarchy' });
    fireEvent.click(within(tree).getByRole('button', { name: 'Select BoilerType' }));
    expect(onSelect).toHaveBeenCalledWith('ns=1;i=3000');
    const device = within(tree).getByRole('button', { name: 'View DeviceType' });
    expect(device).toHaveAttribute('aria-current', 'true');
    fireEvent.click(device);
    expect(onView).toHaveBeenCalledWith('ns=2;i=1002');
    // 見つからない上位の型（ノードクラスが分からない）は閲覧できない
    expect(within(tree).queryByRole('button', { name: /BaseObjectType/ })).toBeNull();
    expect(within(tree).getByText('BaseObjectType')).toBeInTheDocument();
  });

  it('asks for the types of reference NodeSets', () => {
    const { onIncludeReferences } = renderView({ items: [] });
    expect(screen.getByText('This NodeSet defines no types')).toBeInTheDocument();
    const checkbox = screen.getByRole('checkbox', { name: 'Show types of reference NodeSets' });
    expect(checkbox).not.toBeChecked();
    fireEvent.click(checkbox);
    expect(onIncludeReferences).toHaveBeenCalledWith(true);
  });

  it('keeps the checkbox while loading and after a failure', () => {
    renderView(null, true);
    expect(screen.getByRole('checkbox')).toBeChecked();
    expect(screen.getByText('Loading type hierarchy…')).toBeInTheDocument();
  });

  it('is translated', () => {
    renderInJapanese(
      <TypeHierarchyView
        result={{ error: 'x' }}
        selectedNodeId={null}
        viewedNodeId={null}
        includeReferences={false}
        onSelect={vi.fn()}
        onView={vi.fn()}
        onIncludeReferences={vi.fn()}
      />,
    );
    expect(
      screen.getByRole('checkbox', { name: '参照用 NodeSet の型も表示' }),
    ).toBeInTheDocument();
  });
});
