import { screen, fireEvent, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { AddTopLevelNodeForm } from '../components/AddTopLevelNodeForm';

function renderForm(namespacePrefix = '1:') {
  const onAdd = vi.fn();
  renderInEnglish(<AddTopLevelNodeForm namespacePrefix={namespacePrefix} onAdd={onAdd} />);
  return onAdd;
}

describe('AddTopLevelNodeForm', () => {
  it('starts with an Object in the namespace of the model', () => {
    renderForm();
    expect(screen.getByRole('heading', { name: 'Add node' })).toBeInTheDocument();
    expect(screen.getByLabelText('NodeClass')).toHaveValue('Object');
    expect(screen.getByLabelText('BrowseName')).toHaveValue('1:');
    expect(screen.getByRole('button', { name: 'Add node' })).toBeDisabled();
  });

  it('offers every node class that can be placed at the top level', () => {
    renderForm();
    const options = within(screen.getByLabelText('NodeClass'))
      .getAllByRole('option')
      .map((option) => option.textContent);
    expect(options).toEqual([
      'Object',
      'Variable',
      'ObjectType',
      'VariableType',
      'DataType',
      'ReferenceType',
    ]);
  });

  it('adds a node with the chosen class and trimmed BrowseName', () => {
    const onAdd = renderForm();
    fireEvent.change(screen.getByLabelText('NodeClass'), { target: { value: 'DataType' } });
    fireEvent.change(screen.getByLabelText('BrowseName'), { target: { value: ' 1:Status ' } });
    fireEvent.click(screen.getByRole('button', { name: 'Add node' }));
    expect(onAdd).toHaveBeenCalledWith({ nodeClass: 'DataType', browseName: '1:Status' });
  });

  it('does not add a node without a name', () => {
    const onAdd = renderForm('');
    expect(screen.getByLabelText('BrowseName')).toHaveValue('');
    fireEvent.submit(screen.getByRole('form', { name: 'Add node' }));
    expect(onAdd).not.toHaveBeenCalled();
  });

  it('shows its labels in Japanese', () => {
    renderInJapanese(<AddTopLevelNodeForm namespacePrefix="1:" onAdd={vi.fn()} />);
    expect(screen.getByRole('heading', { name: 'ノードを追加' })).toBeInTheDocument();
    expect(screen.getByLabelText('NodeClass')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'ノードを追加' })).toBeDisabled();
  });
});
