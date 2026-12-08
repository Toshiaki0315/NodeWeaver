import { screen, fireEvent, within } from '@testing-library/react';
import { describe, it, expect, vi } from 'vitest';
import { renderInEnglish, renderInJapanese } from './i18n';
import { StateMachineForm } from '../components/StateMachineForm';
import type { StateMachineView } from '../types/nodeset';

const machine: StateMachineView = {
  states: [
    { nodeId: 'ns=1;i=5', browseName: '1:Idle', number: 1, initial: true },
    { nodeId: 'ns=1;i=7', browseName: '1:Running', number: 2, initial: false },
  ],
  transitions: [
    { nodeId: 'ns=1;i=9', browseName: '1:IdleToRunning', number: 1, from: 'ns=1;i=5', to: 'ns=1;i=7' },
    { nodeId: 'ns=1;i=11', browseName: '1:Broken', to: 'ns=1;i=99' },
  ],
};

function renderForm(view: StateMachineView = machine) {
  const handlers = { onAddState: vi.fn(), onAddTransition: vi.fn(), onSelect: vi.fn() };
  renderInEnglish(<StateMachineForm machine={view} namespacePrefix="1:" {...handlers} />);
  return handlers;
}

describe('StateMachineForm', () => {
  it('lists the states and transitions', () => {
    const { onSelect } = renderForm();
    const states = within(screen.getByRole('table', { name: 'States' })).getAllByRole('row');
    expect(states).toHaveLength(3);
    expect(states[1]).toHaveTextContent('1:Idle1Initial');
    expect(states[2]).toHaveTextContent('1:Running2');
    const transitions = within(screen.getByRole('table', { name: 'Transitions' })).getAllByRole(
      'row',
    );
    expect(transitions[1]).toHaveTextContent('1:IdleToRunning11:Idle1:Running');
    // 番号や端の State が分からない Transition
    expect(transitions[2]).toHaveTextContent('1:Broken——ns=1;i=99');
    fireEvent.click(screen.getByRole('button', { name: 'Select 1:Running' }));
    expect(onSelect).toHaveBeenCalledWith('ns=1;i=7');
  });

  it('adds a state with the next number unless one is given', () => {
    const { onAddState } = renderForm();
    const form = screen.getByRole('form', { name: 'Add state' });
    const add = within(form).getByRole('button', { name: 'Add state' });
    expect(add).toBeDisabled();
    fireEvent.change(within(form).getByLabelText('BrowseName'), { target: { value: '1:Error' } });
    fireEvent.click(add);
    expect(onAddState).toHaveBeenLastCalledWith({ browseName: '1:Error', initial: false });

    fireEvent.change(within(form).getByLabelText('BrowseName'), { target: { value: ' 1:Ready ' } });
    fireEvent.change(within(form).getByLabelText('Number'), { target: { value: '10' } });
    fireEvent.click(within(form).getByLabelText('Initial state'));
    fireEvent.click(add);
    expect(onAddState).toHaveBeenLastCalledWith({ browseName: '1:Ready', number: 10, initial: true });
  });

  it('adds a transition between two states', () => {
    const { onAddTransition } = renderForm();
    const form = screen.getByRole('form', { name: 'Add transition' });
    const add = within(form).getByRole('button', { name: 'Add transition' });
    fireEvent.change(within(form).getByLabelText('BrowseName'), {
      target: { value: '1:RunningToIdle' },
    });
    fireEvent.change(within(form).getByLabelText('From'), { target: { value: 'ns=1;i=7' } });
    fireEvent.click(add);
    expect(onAddTransition).toHaveBeenCalledWith({
      browseName: '1:RunningToIdle',
      from: 'ns=1;i=7',
      to: 'ns=1;i=5',
    });
    fireEvent.change(within(form).getByLabelText('Number'), { target: { value: '3' } });
    fireEvent.submit(form);
    expect(onAddTransition).toHaveBeenLastCalledWith({
      browseName: '1:RunningToIdle',
      number: 3,
      from: 'ns=1;i=7',
      to: 'ns=1;i=5',
    });
  });

  it('needs states before transitions and names before adding', () => {
    const { onAddState, onAddTransition } = renderForm({ states: [], transitions: [] });
    expect(screen.getByText('No states yet')).toBeInTheDocument();
    expect(screen.queryByRole('form', { name: 'Add transition' })).toBeNull();
    expect(screen.queryByRole('table', { name: 'Transitions' })).toBeNull();
    const form = screen.getByRole('form', { name: 'Add state' });
    expect(within(form).getByLabelText('BrowseName')).toHaveValue('1:');
    fireEvent.submit(form);
    expect(onAddState).not.toHaveBeenCalled();
    expect(onAddTransition).not.toHaveBeenCalled();
  });

  it('is translated', () => {
    renderInJapanese(
      <StateMachineForm
        machine={machine}
        namespacePrefix="1:"
        onAddState={vi.fn()}
        onAddTransition={vi.fn()}
        onSelect={vi.fn()}
      />,
    );
    expect(screen.getByRole('heading', { name: 'ステートマシン' })).toBeInTheDocument();
    expect(screen.getByRole('form', { name: '状態を追加' })).toBeInTheDocument();
    expect(screen.getByRole('form', { name: '遷移を追加' })).toBeInTheDocument();
    expect(screen.getByLabelText('最初の状態')).not.toBeChecked();
    expect(screen.getByText('初期')).toBeInTheDocument();
  });
});
