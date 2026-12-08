import { screen, fireEvent, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { AddTopLevelNodeForm } from '../components/AddTopLevelNodeForm';
import { types } from './typeFixtures';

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

  describe('Supertype', () => {
    function renderWithTypes() {
      const onAdd = vi.fn();
      renderInEnglish(<AddTopLevelNodeForm namespacePrefix="1:" types={types} onAdd={onAdd} />);
      return onAdd;
    }

    it('is offered for types only, with the types of the same class as candidates', () => {
      renderWithTypes();
      expect(screen.queryByLabelText('Supertype')).toBeNull();
      fireEvent.change(screen.getByLabelText('NodeClass'), { target: { value: 'ObjectType' } });
      const input = screen.getByLabelText('Supertype');
      expect(input).toHaveValue('');
      expect(input).toHaveAttribute('placeholder', 'Default (i=58)');
      const candidates = [...document.querySelectorAll('datalist option')].map((option) =>
        option.getAttribute('value'),
      );
      expect(candidates).toEqual(
        types.filter((type) => type.nodeClass === 'ObjectType').map((type) => type.nodeId),
      );
      fireEvent.change(screen.getByLabelText('NodeClass'), { target: { value: 'DataType' } });
      expect(screen.getByLabelText('Supertype')).toHaveAttribute('placeholder', 'Default (i=22)');
    });

    it('adds a type under the chosen supertype', () => {
      const onAdd = renderWithTypes();
      fireEvent.change(screen.getByLabelText('NodeClass'), { target: { value: 'ObjectType' } });
      fireEvent.change(screen.getByLabelText('Supertype'), { target: { value: ' i=2041 ' } });
      fireEvent.change(screen.getByLabelText('BrowseName'), {
        target: { value: '1:OverheatEventType' },
      });
      fireEvent.click(screen.getByRole('button', { name: 'Add node' }));
      expect(onAdd).toHaveBeenCalledWith({
        nodeClass: 'ObjectType',
        browseName: '1:OverheatEventType',
        supertype: 'i=2041',
      });
    });

    it('forgets the supertype when the node class changes', () => {
      const onAdd = renderWithTypes();
      fireEvent.change(screen.getByLabelText('NodeClass'), { target: { value: 'ObjectType' } });
      fireEvent.change(screen.getByLabelText('Supertype'), { target: { value: 'i=2041' } });
      fireEvent.change(screen.getByLabelText('NodeClass'), { target: { value: 'VariableType' } });
      expect(screen.getByLabelText('Supertype')).toHaveValue('');
      fireEvent.change(screen.getByLabelText('BrowseName'), { target: { value: '1:SpeedType' } });
      fireEvent.click(screen.getByRole('button', { name: 'Add node' }));
      expect(onAdd).toHaveBeenCalledWith({ nodeClass: 'VariableType', browseName: '1:SpeedType' });
    });

    it('labels the supertype in Japanese', () => {
      renderInJapanese(<AddTopLevelNodeForm namespacePrefix="1:" types={types} onAdd={vi.fn()} />);
      fireEvent.change(screen.getByLabelText('NodeClass'), { target: { value: 'ObjectType' } });
      expect(screen.getByLabelText('上位の型')).toHaveAttribute('placeholder', '既定 (i=58)');
    });
  });

  describe('TypeDefinition', () => {
    function renderWithTypes() {
      const onAdd = vi.fn();
      renderInEnglish(<AddTopLevelNodeForm namespacePrefix="1:" types={types} onAdd={onAdd} />);
      return onAdd;
    }

    function typeOptions() {
      return within(screen.getByLabelText('TypeDefinition'))
        .getAllByRole('option')
        .map((option) => [option.getAttribute('value'), option.textContent]);
    }

    it('offers the concrete types of the NodeSet that fit the node class', () => {
      renderWithTypes();
      expect(screen.getByLabelText('TypeDefinition')).toHaveValue('');
      expect(typeOptions()).toEqual([
        ['', 'Default'],
        ['ns=1;i=3001', 'BoilerType (ns=1;i=3001)'],
      ]);
      fireEvent.change(screen.getByLabelText('NodeClass'), { target: { value: 'Variable' } });
      expect(typeOptions()).toEqual([
        ['', 'Default'],
        ['ns=1;i=3003', 'RangeType (ns=1;i=3003)'],
      ]);
      fireEvent.change(screen.getByLabelText('NodeClass'), { target: { value: 'ObjectType' } });
      expect(screen.queryByLabelText('TypeDefinition')).toBeNull();
    });

    it('adds an instance of the chosen type', () => {
      const onAdd = renderWithTypes();
      fireEvent.change(screen.getByLabelText('TypeDefinition'), {
        target: { value: 'ns=1;i=3001' },
      });
      fireEvent.change(screen.getByLabelText('BrowseName'), { target: { value: '1:Boiler1' } });
      fireEvent.click(screen.getByRole('button', { name: 'Add node' }));
      expect(onAdd).toHaveBeenCalledWith({
        nodeClass: 'Object',
        browseName: '1:Boiler1',
        typeDefinition: 'ns=1;i=3001',
      });
    });

    it('forgets the chosen type when the node class changes', () => {
      const onAdd = renderWithTypes();
      fireEvent.change(screen.getByLabelText('TypeDefinition'), {
        target: { value: 'ns=1;i=3001' },
      });
      fireEvent.change(screen.getByLabelText('NodeClass'), { target: { value: 'Variable' } });
      fireEvent.change(screen.getByLabelText('NodeClass'), { target: { value: 'Object' } });
      expect(screen.getByLabelText('TypeDefinition')).toHaveValue('');
      fireEvent.change(screen.getByLabelText('BrowseName'), { target: { value: '1:Plain' } });
      fireEvent.click(screen.getByRole('button', { name: 'Add node' }));
      expect(onAdd).toHaveBeenCalledWith({ nodeClass: 'Object', browseName: '1:Plain' });
    });

    it('labels the default type in Japanese', () => {
      renderInJapanese(<AddTopLevelNodeForm namespacePrefix="1:" types={types} onAdd={vi.fn()} />);
      expect(
        within(screen.getByLabelText('TypeDefinition')).getByRole('option', { name: '既定' }),
      ).toBeInTheDocument();
    });
  });
});
