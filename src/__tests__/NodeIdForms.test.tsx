import { fireEvent, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { ChangeNodeIdForm, RenumberForm } from '../components/NodeIdForms';
import { renderInEnglish, renderInJapanese } from './i18n';

describe('ChangeNodeIdForm', () => {
  it('changes the NodeId once a different one is typed', () => {
    const onChange = vi.fn();
    renderInEnglish(<ChangeNodeIdForm nodeId="ns=1;i=1001" onChange={onChange} />);
    const form = screen.getByRole('form', { name: 'Change NodeId' });
    const input = within(form).getByLabelText('New NodeId');
    const button = within(form).getByRole('button', { name: 'Change' });
    expect(input).toHaveValue('ns=1;i=1001');
    expect(within(form).getByText(/References, ParentNodeId/)).toBeInTheDocument();
    // 今と同じ、または空のときは変えられない
    expect(button).toBeDisabled();
    fireEvent.change(input, { target: { value: '  ' } });
    expect(button).toBeDisabled();

    fireEvent.change(input, { target: { value: ' ns=1;s=Boiler ' } });
    fireEvent.click(button);
    expect(onChange).toHaveBeenCalledWith('ns=1;s=Boiler');
  });
});

describe('RenumberForm', () => {
  it('renumbers from the first NodeId', () => {
    const onRenumber = vi.fn();
    renderInEnglish(<RenumberForm count={1} onRenumber={onRenumber} />);
    const form = screen.getByRole('form', { name: 'Renumber with children' });
    const input = within(form).getByLabelText('First NodeId');
    const button = within(form).getByRole('button', { name: 'Renumber' });
    expect(input).toHaveAttribute('placeholder', 'ns=1;i=1000');
    expect(within(form).getByText(/parents before their children/)).toBeInTheDocument();
    expect(button).toBeDisabled();

    fireEvent.change(input, { target: { value: ' ns=1;i=5000 ' } });
    fireEvent.click(button);
    expect(onRenumber).toHaveBeenCalledWith('ns=1;i=5000');
  });

  it('names how many nodes it renumbers', () => {
    renderInEnglish(<RenumberForm count={3} onRenumber={vi.fn()} />);
    expect(
      screen.getByRole('form', { name: 'Renumber 3 nodes with children' }),
    ).toBeInTheDocument();
  });

  it('is written in Japanese too', () => {
    renderInJapanese(
      <>
        <ChangeNodeIdForm nodeId="ns=1;i=1" onChange={vi.fn()} />
        <RenumberForm count={2} onRenumber={vi.fn()} />
      </>,
    );
    expect(screen.getByRole('form', { name: 'NodeId の変更' })).toBeInTheDocument();
    expect(screen.getByLabelText('新しい NodeId')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '変更' })).toBeInTheDocument();
    expect(
      screen.getByRole('form', { name: '2 件のノードを子孫ごと振り直す' }),
    ).toBeInTheDocument();
    expect(screen.getByLabelText('最初の NodeId')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '振り直す' })).toBeInTheDocument();
  });
});
