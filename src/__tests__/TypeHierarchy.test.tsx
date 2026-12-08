import { screen, fireEvent, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { InheritedMembers } from '../components/InheritedMembers';
import { TypeHierarchyView } from '../components/TypeHierarchyView';
import type { InheritedMember, TypeTreeItem } from '../types/nodeset';

const pressure: InheritedMember = {
  browseName: '1:Pressure',
  displayName: 'Pressure',
  nodeClass: 'Variable',
  referenceType: 'HasComponent',
  modellingRule: 'Mandatory',
  declaredBy: 'ns=1;i=3000',
  declaredByLabel: 'BoilerType',
  nodeId: 'ns=1;i=3001',
};

const serialNumber: InheritedMember = {
  browseName: '2:SerialNumber',
  displayName: 'SerialNumber',
  nodeClass: 'Variable',
  referenceType: 'HasProperty',
  declaredBy: 'ns=2;i=1002',
  declaredByLabel: 'DeviceType',
};

describe('InheritedMembers', () => {
  it('lists inherited members with the type they come from', () => {
    const onSelect = vi.fn();
    renderInEnglish(
      <InheritedMembers result={{ members: [pressure, serialNumber] }} onSelect={onSelect} {...viewProps} />,
    );
    const table = screen.getByRole('table', { name: 'Inherited members' });
    const rows = within(table).getAllByRole('row');
    expect(rows[1]).toHaveTextContent('1:PressureVariableHasComponentMandatoryBoilerType');
    expect(rows[2]).toHaveTextContent('2:SerialNumberVariableHasProperty—DeviceType');

    // 編集中の NodeSet にある子ノードは選べる
    fireEvent.click(within(rows[1]).getByRole('button', { name: 'Select 1:Pressure' }));
    expect(onSelect).toHaveBeenCalledWith('ns=1;i=3001');
    expect(within(rows[2]).queryByRole('button')).toBeNull();
  });

  it('tells when it is loading, failed or has nothing to show', () => {
    const { rerender } = renderInEnglish(<InheritedMembers result={null} onSelect={vi.fn()} {...viewProps} />);
    expect(screen.getByText('Loading inherited members…')).toBeInTheDocument();
    rerender(<InheritedMembers result={{ error: 'gone' }} onSelect={vi.fn()} {...viewProps} />);
    expect(screen.getByText('Failed to load inherited members: gone')).toBeInTheDocument();
    rerender(<InheritedMembers result={{ members: [] }} onSelect={vi.fn()} {...viewProps} />);
    expect(screen.getByText(/^No inherited members/)).toBeInTheDocument();
  });

  it('is labelled in Japanese', () => {
    renderInJapanese(<InheritedMembers result={{ members: [pressure] }} onSelect={vi.fn()} {...viewProps} />);
    expect(screen.getByRole('table', { name: '継承した子ノード' })).toBeInTheDocument();
    expect(screen.getByRole('columnheader', { name: '継承元' })).toBeInTheDocument();
  });
});

const tree: TypeTreeItem[] = [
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

/** 参照用 NodeSet の型の閲覧に関する props（ここでは使わない） */
const viewProps = {
  viewedNodeId: null,
  includeReferences: false,
  onIncludeReferences: vi.fn(),
  onView: vi.fn(),
};

describe('TypeHierarchyView', () => {
  it('shows the supertypes and selects the types of the NodeSet', () => {
    const onSelect = vi.fn();
    renderInEnglish(
      <TypeHierarchyView result={{ items: tree }} selectedNodeId={null} onSelect={onSelect} {...viewProps} />,
    );
    const view = screen.getByRole('tree', { name: 'Type hierarchy' });
    const items = within(view).getAllByRole('treeitem');
    expect(items.map((item) => item.getAttribute('aria-level'))).toEqual(['1', '2', '3']);
    expect(within(items[1]).getByText('DeviceType')).toHaveAttribute('title', 'ns=2;i=1002');
    expect(within(items[1]).getAllByText('abstract')[0]).toBeInTheDocument();
    // 参照用 NodeSet の型は選べない（閲覧はできる）
    expect(screen.queryByRole('button', { name: 'Select DeviceType' })).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: 'Select BoilerType' }));
    expect(onSelect).toHaveBeenCalledWith('ns=1;i=3000');
  });

  it('marks the selected type', () => {
    renderInEnglish(
      <TypeHierarchyView
        result={{ items: tree }}
        selectedNodeId="ns=1;i=3000"
        onSelect={vi.fn()}
        {...viewProps}
      />,
    );
    expect(screen.getByRole('button', { name: 'Select BoilerType' })).toHaveAttribute(
      'aria-current',
      'true',
    );
  });

  it('tells when it is loading, failed or has no types', () => {
    const { rerender } = renderInJapanese(
      <TypeHierarchyView result={null} selectedNodeId={null} onSelect={vi.fn()} {...viewProps} />,
    );
    expect(screen.getByText('型階層を読み込み中…')).toBeInTheDocument();
    rerender(
      <TypeHierarchyView result={{ error: 'gone' }} selectedNodeId={null} onSelect={vi.fn()} {...viewProps} />,
    );
    expect(screen.getByText('型階層を読み込めませんでした: gone')).toBeInTheDocument();
    rerender(<TypeHierarchyView result={{ items: [] }} selectedNodeId={null} onSelect={vi.fn()} {...viewProps} />);
    expect(screen.getByText('この NodeSet は型を定義していません')).toBeInTheDocument();
  });
});
