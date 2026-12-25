import { fireEvent, screen, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { NodeIdAssignmentDialog } from '../components/NodeIdAssignmentDialog';
import type { NodeIdAssignment } from '../types/nodeset';

const plan: NodeIdAssignment = {
  assigned: [
    { symbolicName: 'BoilerType_Drum', from: 'ns=1;i=2', to: 'ns=1;i=20' },
    { symbolicName: 'Plant1', from: 'ns=1;s=Plant', to: 'ns=1;i=30' },
  ],
  unmatched: ['Gone'],
  ambiguous: ['Motor1', 'Node'],
  conflicts: [{ symbolicName: 'Plant1_Drum', nodeId: 'ns=1;i=4' }],
  invalidLines: [10, 11],
};

function renderDialog(current: NodeIdAssignment | null = plan, error?: string) {
  const onPick = vi.fn();
  const onAssign = vi.fn();
  const onClose = vi.fn();
  renderInEnglish(
    <NodeIdAssignmentDialog
      fileName="Boiler.NodeIds.csv"
      plan={current}
      error={error}
      onPick={onPick}
      onAssign={onAssign}
      onClose={onClose}
    />,
  );
  return {
    dialog: screen.getByRole('dialog', { name: 'Assign NodeIds from CSV' }),
    onPick,
    onAssign,
    onClose,
  };
}

describe('NodeIdAssignmentDialog', () => {
  it('lists the NodeIds to change and the lines that cannot be used', () => {
    const { dialog, onAssign, onPick } = renderDialog();
    expect(dialog).toHaveTextContent('Boiler.NodeIds.csv');
    const rows = within(within(dialog).getByRole('table')).getAllByRole('row');
    expect(rows.map((row) => row.textContent)).toEqual([
      'SymbolicNameCurrent NodeIdNew NodeId',
      'BoilerType_Drumns=1;i=2ns=1;i=20',
      'Plant1ns=1;s=Plantns=1;i=30',
    ]);
    expect(dialog).toHaveTextContent('No node matches: Gone');
    expect(dialog).toHaveTextContent('More than one node matches: Motor1, Node');
    expect(dialog).toHaveTextContent('ns=1;i=4 is used by another node: Plant1_Drum');
    expect(dialog).toHaveTextContent('Lines that could not be read: 10, 11');

    fireEvent.click(within(dialog).getByRole('button', { name: 'Change 2 NodeIds' }));
    expect(onAssign).toHaveBeenCalled();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Choose another file…' }));
    expect(onPick).toHaveBeenCalled();
  });

  it('cannot assign when nothing changes and shows why reading failed', () => {
    const { dialog, onClose } = renderDialog(
      { assigned: [], unmatched: [], ambiguous: [], conflicts: [], invalidLines: [] },
      'Could not read the file',
    );
    expect(within(dialog).queryByRole('table')).toBeNull();
    expect(dialog).toHaveTextContent('Every NodeId already matches the CSV file.');
    expect(within(dialog).getByRole('button', { name: 'Change 0 NodeIds' })).toBeDisabled();
    expect(within(dialog).getByRole('alert')).toHaveTextContent('Could not read the file');
    fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(onClose).toHaveBeenCalled();
  });

  it('shows nothing but the error when the file could not be read', () => {
    const { dialog, onClose } = renderDialog(null, 'Could not read the file');
    expect(dialog).not.toHaveTextContent('Every NodeId');
    expect(within(dialog).getByRole('button', { name: 'Change 0 NodeIds' })).toBeDisabled();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    expect(onClose).toHaveBeenCalled();
  });

  it('is shown in Japanese', () => {
    renderInJapanese(
      <NodeIdAssignmentDialog
        fileName="ids.csv"
        plan={{ ...plan, assigned: plan.assigned.slice(0, 1) }}
        onPick={vi.fn()}
        onAssign={vi.fn()}
        onClose={vi.fn()}
      />,
    );
    const dialog = screen.getByRole('dialog', { name: 'NodeId 一覧 CSV に合わせる' });
    expect(within(dialog).getByRole('button', { name: 'NodeId を 1 件変える' })).toBeEnabled();
    expect(dialog).toHaveTextContent('合うノードがありません: Gone');
    expect(dialog).toHaveTextContent('合うノードが複数あります: Motor1、Node');
  });
});
