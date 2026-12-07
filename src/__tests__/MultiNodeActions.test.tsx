import { screen, fireEvent, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { MultiNodeActions } from '../components/MultiNodeActions';
import { sampleOverview } from './fixtures';
import { types } from './typeFixtures';
import type { UANode } from '../types/nodeset';

const [sampleDevice, temperature, unit, reset] = sampleOverview.nodes;

function renderActions(nodes: UANode[] = [temperature, reset]) {
  const handlers = {
    onDelete: vi.fn(),
    onDuplicate: vi.fn(),
    onMove: vi.fn(),
    onRenumber: vi.fn(),
  };
  renderInEnglish(
    <MultiNodeActions nodes={nodes} parentCandidates={sampleOverview.nodes} {...handlers} />,
  );
  return handlers;
}

describe('MultiNodeActions', () => {
  it('lists the selected nodes', () => {
    renderActions();
    expect(screen.getByRole('heading', { name: '2 nodes selected' })).toBeInTheDocument();
    const list = screen.getByRole('list', { name: '2 nodes selected' });
    expect(
      within(list)
        .getAllByRole('listitem')
        .map((item) => item.textContent),
    ).toEqual(['VariableTemperature', 'MethodReset']);
    expect(screen.getByText(/Shift-click/)).toBeInTheDocument();
  });

  it('renumbers the selected nodes with their children', () => {
    const { onRenumber } = renderActions();
    const form = screen.getByRole('form', { name: 'Renumber 2 nodes with children' });
    fireEvent.change(within(form).getByLabelText('First NodeId'), {
      target: { value: 'ns=1;i=7000' },
    });
    fireEvent.click(within(form).getByRole('button', { name: 'Renumber' }));
    expect(onRenumber).toHaveBeenCalledWith('ns=1;i=7000');
  });

  it('duplicates and deletes the selected nodes', () => {
    const { onDuplicate, onDelete } = renderActions();
    fireEvent.click(screen.getByRole('button', { name: 'Duplicate 2 nodes' }));
    expect(onDuplicate).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole('button', { name: 'Delete 2 nodes' }));
    expect(onDelete).toHaveBeenCalledTimes(1);
  });

  it('moves the selected nodes under another parent', () => {
    const { onMove } = renderActions();
    const form = screen.getByRole('form', { name: 'Move 2 nodes to another parent' });
    const input = within(form).getByLabelText('New parent');
    const list = document.getElementById(input.getAttribute('list') ?? '');
    // 選んだノードは移動先の候補にしない
    expect(Array.from(list?.querySelectorAll('option') ?? []).map((o) => o.value)).toEqual([
      'i=85',
      sampleDevice.nodeId,
      unit.nodeId,
    ]);
    fireEvent.change(input, { target: { value: 'i=85' } });
    fireEvent.change(within(form).getByLabelText('ReferenceType'), {
      target: { value: 'Organizes' },
    });
    fireEvent.click(within(form).getByRole('button', { name: 'Move' }));
    expect(onMove).toHaveBeenCalledWith({ parent: 'i=85', referenceType: 'Organizes' });
  });

  it('offers moving only when every selected node can be moved', () => {
    renderActions([temperature, types[0]]);
    expect(screen.queryByRole('form', { name: 'Move 2 nodes to another parent' })).toBeNull();
    // 番号の振り直しは型も含めてできる
    expect(screen.getByRole('form', { name: 'Renumber 2 nodes with children' })).toBeInTheDocument();
    expect(
      screen.getByText('Only Objects, Variables and Methods can be moved together'),
    ).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Duplicate 2 nodes' })).toBeInTheDocument();
  });

  it('is shown in Japanese', () => {
    renderInJapanese(
      <MultiNodeActions
        nodes={[temperature, reset, unit]}
        parentCandidates={sampleOverview.nodes}
        onDelete={vi.fn()}
        onDuplicate={vi.fn()}
        onMove={vi.fn()}
        onRenumber={vi.fn()}
      />,
    );
    expect(screen.getByRole('heading', { name: '3 件のノードを選択中' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '3 件のノードを複製' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '3 件のノードを削除' })).toBeInTheDocument();
    expect(screen.getByRole('form', { name: '3 件のノードを別の親へ移動' })).toBeInTheDocument();
    expect(screen.getByText(/Shift/)).toHaveTextContent('⌘');
  });
});
