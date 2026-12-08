import { screen, fireEvent } from '@testing-library/react';
import { describe, it, expect, vi } from 'vitest';
import { renderInEnglish, renderInJapanese } from './i18n';
import { DesignNotesForm } from '../components/DesignNotesForm';
import type { DesignNotes } from '../types/nodeset';

function renderForm(notes: DesignNotes | null = { owner: 'PLC 1', updateCycle: '100 ms' }) {
  const onUpdate = vi.fn();
  renderInEnglish(<DesignNotesForm notes={notes} onUpdate={onUpdate} />);
  return onUpdate;
}

const apply = () => fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
const change = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });

describe('DesignNotesForm', () => {
  it('shows the recorded notes', () => {
    renderForm();
    expect(screen.getByRole('form', { name: 'Design notes' })).toBeInTheDocument();
    expect(screen.getByLabelText('Owner')).toHaveValue('PLC 1');
    expect(screen.getByLabelText('Update cycle')).toHaveValue('100 ms');
    expect(screen.getByLabelText('Retention')).toHaveValue('');
    expect(screen.getByLabelText('Error condition')).toHaveValue('');
    expect(screen.getByLabelText('Verification')).toHaveValue('');
    expect(screen.getByLabelText('Remarks')).toHaveValue('');
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
  });

  it('submits the edited notes without the empty ones', () => {
    const onUpdate = renderForm();
    change('Owner', ' ');
    change('Error condition', ' Sensor fault ');
    change('Remarks', 'Spare\nsignal');
    apply();
    expect(onUpdate).toHaveBeenCalledWith({
      updateCycle: '100 ms',
      errorCondition: 'Sensor fault',
      remarks: 'Spare\nsignal',
    });
  });

  it('starts empty for a node without notes and does not submit unchanged notes', () => {
    const onUpdate = renderForm(null);
    expect(screen.getByLabelText('Owner')).toHaveValue('');
    change('Owner', '  ');
    fireEvent.submit(screen.getByRole('form', { name: 'Design notes' }));
    expect(onUpdate).not.toHaveBeenCalled();
  });

  it('is translated', () => {
    renderInJapanese(<DesignNotesForm notes={null} onUpdate={vi.fn()} />);
    expect(screen.getByRole('form', { name: '設計メモ' })).toBeInTheDocument();
    for (const label of ['担当', '更新周期', '保持性', 'エラー条件', '検証方法', '備考']) {
      expect(screen.getByLabelText(label)).toBeInTheDocument();
    }
  });
});
