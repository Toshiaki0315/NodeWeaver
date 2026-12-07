import { fireEvent, screen, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { ComparisonPane } from '../components/ComparisonPane';
import type { NodeSetComparison } from '../types/nodeset';

const comparison: NodeSetComparison = {
  name: 'old.xml',
  nodes: [
    { kind: 'added', nodeId: 'ns=1;i=3', nodeClass: 'Object', browseName: '1:Pump' },
    {
      kind: 'changed',
      nodeId: 'ns=1;i=2',
      nodeClass: 'Variable',
      browseName: '1:Temperature',
      changes: [
        { attribute: 'DataType', before: 'Double', after: 'Float' },
        { attribute: 'Description', after: 'Water temperature' },
        { attribute: 'Reference', before: 'Organizes ← i=85' },
      ],
    },
    {
      kind: 'removed',
      nodeId: 'nsu=urn:elsewhere;s=Valve',
      nodeClass: 'Object',
      browseName: 'urn:elsewhere:Valve',
    },
  ],
};

function renderPane(current: NodeSetComparison = comparison) {
  const onSelect = vi.fn();
  const onCompareAgain = vi.fn();
  const onClose = vi.fn();
  renderInEnglish(
    <ComparisonPane
      comparison={current}
      onSelect={onSelect}
      onCompareAgain={onCompareAgain}
      onClose={onClose}
    />,
  );
  return { onSelect, onCompareAgain, onClose };
}

describe('ComparisonPane', () => {
  it('summarizes and lists the differing nodes', () => {
    renderPane();
    const pane = screen.getByRole('region', { name: 'Differences from old.xml' });
    expect(within(pane).getByText('1 added, 1 removed, 1 changed')).toBeInTheDocument();
    const rows = within(pane).getAllByRole('row').slice(1);
    expect(rows.map((row) => within(row).getAllByRole('cell')[0].textContent)).toEqual([
      'Added',
      'Changed',
      'Removed',
    ]);
    expect(within(rows[2]).getByText('nsu=urn:elsewhere;s=Valve')).toBeInTheDocument();
    expect(within(rows[2]).queryByRole('button')).not.toBeInTheDocument();
  });

  it('shows each changed attribute with its old and new value', () => {
    renderPane();
    const changes = within(screen.getAllByRole('row')[2]).getAllByRole('listitem');
    expect(changes.map((item) => item.textContent)).toEqual([
      'DataType: Double → Float',
      'Description (added): Water temperature',
      'Reference (removed): Organizes ← i=85',
    ]);
  });

  it('selects nodes of the open NodeSet', () => {
    const { onSelect } = renderPane();
    fireEvent.click(screen.getByRole('button', { name: 'ns=1;i=2' }));
    expect(onSelect).toHaveBeenCalledWith('ns=1;i=2');
  });

  it('filters by the kind of difference', () => {
    renderPane();
    fireEvent.change(screen.getByLabelText('Show'), { target: { value: 'removed' } });
    expect(screen.getAllByRole('row')).toHaveLength(2);
    expect(screen.getByText('urn:elsewhere:Valve')).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText('Show'), { target: { value: 'all' } });
    expect(screen.getAllByRole('row')).toHaveLength(4);
  });

  it('compares again and closes', () => {
    const { onCompareAgain, onClose } = renderPane();
    fireEvent.click(screen.getByRole('button', { name: 'Compare again' }));
    expect(onCompareAgain).toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(onClose).toHaveBeenCalled();
  });

  it('says when there are no differences', () => {
    renderPane({ name: 'same.xml', nodes: [] });
    expect(screen.getByText('No differences.')).toBeInTheDocument();
    expect(screen.queryByRole('table')).not.toBeInTheDocument();
    expect(screen.queryByLabelText('Show')).not.toBeInTheDocument();
  });

  it('speaks Japanese', () => {
    renderInJapanese(
      <ComparisonPane
        comparison={comparison}
        onSelect={vi.fn()}
        onCompareAgain={vi.fn()}
        onClose={vi.fn()}
      />,
    );
    expect(screen.getByRole('region', { name: 'old.xml との違い' })).toBeInTheDocument();
    expect(screen.getByText('追加 1・削除 1・変更 1')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'もう一度比べる' })).toBeInTheDocument();
    expect(
      within(screen.getAllByRole('row')[2])
        .getAllByRole('listitem')
        .map((item) => item.textContent),
    ).toEqual([
      'DataType: Double → Float',
      'Description（追加）: Water temperature',
      'Reference（削除）: Organizes ← i=85',
    ]);
  });
});
