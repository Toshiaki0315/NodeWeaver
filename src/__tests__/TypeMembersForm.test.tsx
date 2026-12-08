import { screen, fireEvent, within } from '@testing-library/react';
import { describe, it, expect, vi } from 'vitest';
import { renderInEnglish, renderInJapanese } from './i18n';
import { TypeMembersForm, type TypeMembersResult } from '../components/TypeMembersForm';
import type { AvailableMember } from '../types/nodeset';

const flow: AvailableMember = {
  browseName: '1:Flow',
  displayName: 'Flow',
  nodeClass: 'Variable',
  modellingRule: 'Optional',
  declaredByLabel: 'PumpType',
};
const notes: AvailableMember = {
  browseName: '1:Notes',
  displayName: 'Notes',
  nodeClass: 'Object',
  modellingRule: 'Optional',
  declaredByLabel: 'MachineType',
};
const axis: AvailableMember = {
  browseName: '1:<Axis>',
  displayName: '<Axis>',
  nodeClass: 'Object',
  modellingRule: 'OptionalPlaceholder',
  declaredByLabel: 'MachineType',
};

function renderForm(result: TypeMembersResult = { members: [flow, notes, axis] }) {
  const onAdd = vi.fn();
  renderInEnglish(<TypeMembersForm result={result} onAdd={onAdd} />);
  return onAdd;
}

describe('TypeMembersForm', () => {
  it('lists the members of the type that the instance does not have yet', () => {
    renderForm();
    const form = screen.getByRole('form', { name: 'Add members of the type' });
    const rows = within(form)
      .getAllByRole('row')
      .slice(1)
      .map((row) => within(row).getAllByRole('cell').map((cell) => cell.textContent));
    expect(rows).toEqual([
      ['1:Flow', 'Variable', 'Optional', 'PumpType'],
      ['1:Notes', 'Object', 'Optional', 'MachineType'],
      ['1:<Axis>', 'Object', 'OptionalPlaceholder', 'MachineType'],
    ]);
    expect(screen.getByRole('button', { name: 'Add members' })).toBeDisabled();
  });

  it('adds the checked members', () => {
    const onAdd = renderForm();
    fireEvent.click(screen.getByRole('checkbox', { name: '1:Flow' }));
    fireEvent.click(screen.getByRole('checkbox', { name: '1:Notes' }));
    fireEvent.click(screen.getByRole('checkbox', { name: '1:Flow' }));
    fireEvent.click(screen.getByRole('button', { name: 'Add members' }));
    expect(onAdd).toHaveBeenCalledWith([{ declaration: '1:Notes' }]);
  });

  it('adds a named child from a placeholder', () => {
    const onAdd = renderForm();
    expect(screen.queryByRole('checkbox', { name: '1:<Axis>' })).toBeNull();
    fireEvent.change(screen.getByLabelText('BrowseName of the new 1:<Axis>'), {
      target: { value: ' 1:AxisX ' },
    });
    fireEvent.click(screen.getByRole('checkbox', { name: '1:Flow' }));
    fireEvent.click(screen.getByRole('button', { name: 'Add members' }));
    expect(onAdd).toHaveBeenCalledWith([
      { declaration: '1:Flow' },
      { declaration: '1:<Axis>', browseName: '1:AxisX' },
    ]);
  });

  it('does not add anything when nothing is chosen', () => {
    const onAdd = renderForm();
    fireEvent.change(screen.getByLabelText('BrowseName of the new 1:<Axis>'), {
      target: { value: '1:' },
    });
    fireEvent.submit(screen.getByRole('form', { name: 'Add members of the type' }));
    expect(onAdd).not.toHaveBeenCalled();
  });

  it('shows nothing while loading or when the type has nothing to add', () => {
    renderForm(null);
    expect(screen.queryByRole('form')).toBeNull();
    renderForm({ members: [] });
    expect(screen.queryByRole('form')).toBeNull();
  });

  it('reports when the members cannot be loaded', () => {
    renderForm({ error: 'No NodeSet is open' });
    expect(
      screen.getByText('Failed to load the members of the type: No NodeSet is open'),
    ).toBeInTheDocument();
  });

  it('shows its labels in Japanese', () => {
    renderInJapanese(<TypeMembersForm result={{ members: [axis] }} onAdd={vi.fn()} />);
    expect(screen.getByRole('form', { name: '型のメンバーを追加' })).toBeInTheDocument();
    expect(screen.getByLabelText('新しい 1:<Axis> の BrowseName')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'メンバーを追加' })).toBeDisabled();
    expect(screen.getByRole('columnheader', { name: '宣言元' })).toBeInTheDocument();
  });

  it('reports a failure in Japanese', () => {
    renderInJapanese(<TypeMembersForm result={{ error: 'x' }} onAdd={vi.fn()} />);
    expect(screen.getByText('型のメンバーを読み込めませんでした: x')).toBeInTheDocument();
  });
});
