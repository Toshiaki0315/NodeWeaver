import { fireEvent, screen, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { ReferenceNodeSetsDialog } from '../components/ReferenceNodeSetsDialog';
import type { ReferenceSummary } from '../types/nodeset';
import { DI_URI, diReferences } from './typeFixtures';

function renderDialog(nodesets: ReferenceSummary[] = diReferences.nodesets, error?: string) {
  const onLoad = vi.fn();
  const onRemove = vi.fn();
  const onClose = vi.fn();
  renderInEnglish(
    <ReferenceNodeSetsDialog
      nodesets={nodesets}
      error={error}
      onLoad={onLoad}
      onRemove={onRemove}
      onClose={onClose}
    />,
  );
  return {
    dialog: screen.getByRole('dialog', { name: 'Reference NodeSets' }),
    onLoad,
    onRemove,
    onClose,
  };
}

describe('ReferenceNodeSetsDialog', () => {
  it('lists the loaded NodeSets and whether their types can be used', () => {
    const { dialog } = renderDialog();
    const rows = within(dialog).getAllByRole('row');
    expect(rows).toHaveLength(3);
    expect(
      within(rows[1])
        .getAllByRole('cell')
        .map((cell) => cell.textContent),
    ).toEqual(['Opc.Ua.Di.NodeSet2.xml', DI_URI, '3', 'Available', 'Remove']);
    expect(rows[2]).toHaveTextContent('Add this namespace in Model info to use its types');
  });

  it('loads, removes and closes', () => {
    const { dialog, onLoad, onRemove, onClose } = renderDialog();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Load NodeSet…' }));
    expect(onLoad).toHaveBeenCalledTimes(1);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Remove Opc.Ua.Di.NodeSet2.xml' }));
    expect(onRemove).toHaveBeenCalledWith(DI_URI);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(2);
    fireEvent.keyDown(dialog, { key: 'Enter' });
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('says when nothing is loaded and shows why the last action failed', () => {
    const { dialog } = renderDialog([], 'Cannot read the file');
    expect(within(dialog).getByText('No reference NodeSets are loaded')).toBeInTheDocument();
    expect(within(dialog).queryByRole('table')).toBeNull();
    expect(within(dialog).getByRole('alert')).toHaveTextContent('Cannot read the file');
  });

  it('is shown in Japanese', () => {
    renderInJapanese(
      <ReferenceNodeSetsDialog
        nodesets={diReferences.nodesets}
        onLoad={vi.fn()}
        onRemove={vi.fn()}
        onClose={vi.fn()}
      />,
    );
    const dialog = screen.getByRole('dialog', { name: '参照 NodeSet' });
    expect(within(dialog).getByText('使用可能')).toBeInTheDocument();
    expect(
      within(dialog).getByRole('button', { name: 'Opc.Ua.Di.NodeSet2.xml を外す' }),
    ).toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: 'NodeSet を読み込む…' })).toBeInTheDocument();
  });
});
