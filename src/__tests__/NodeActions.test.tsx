import { screen, fireEvent, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { NodeActions } from '../components/NodeActions';
import { sampleOverview } from './fixtures';
import { types } from './typeFixtures';
import type { UANode } from '../types/nodeset';

const temperature = sampleOverview.nodes[1];

function renderActions(node: UANode = temperature) {
  const handlers = {
    onUpdate: vi.fn(),
    onAddChild: vi.fn(),
    onDelete: vi.fn(),
    onDuplicate: vi.fn(),
    onMove: vi.fn(),
    onChangeNodeId: vi.fn(),
    onRenumber: vi.fn(),
  };
  renderInEnglish(
    <NodeActions node={node} parentCandidates={sampleOverview.nodes} {...handlers} />,
  );
  return handlers;
}

function change(label: string, value: string) {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

describe('NodeActions', () => {
  it('changes the NodeId and renumbers the node with its children', () => {
    const { onChangeNodeId, onRenumber } = renderActions();
    const change = screen.getByRole('form', { name: 'Change NodeId' });
    fireEvent.change(within(change).getByLabelText('New NodeId'), {
      target: { value: 'ns=1;i=900' },
    });
    fireEvent.click(within(change).getByRole('button', { name: 'Change' }));
    expect(onChangeNodeId).toHaveBeenCalledWith('ns=1;i=900');

    const renumber = screen.getByRole('form', { name: 'Renumber with children' });
    fireEvent.change(within(renumber).getByLabelText('First NodeId'), {
      target: { value: 'ns=1;i=5000' },
    });
    fireEvent.click(within(renumber).getByRole('button', { name: 'Renumber' }));
    expect(onRenumber).toHaveBeenCalledWith('ns=1;i=5000');
  });

  it('prefills the edit form with the current attributes', () => {
    renderActions();
    expect(screen.getByLabelText('BrowseName')).toHaveValue('1:Temperature');
    expect(screen.getByLabelText('DisplayName')).toHaveValue('Temperature');
    expect(screen.getByLabelText('Locale')).toHaveValue('en');
    expect(screen.getByLabelText('Description')).toHaveValue('Current temperature');
  });

  it('submits edited attributes', () => {
    const { onUpdate } = renderActions();
    change('BrowseName', '1:Temp');
    change('DisplayName', '温度');
    change('Locale', 'ja');
    change('Description', 'Measured');
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));

    expect(onUpdate).toHaveBeenCalledWith({
      browseName: '1:Temp',
      displayName: { text: '温度', locale: 'ja' },
      description: { text: 'Measured' },
    });
  });

  it('omits empty locale and description', () => {
    const { onUpdate } = renderActions();
    change('Locale', ' ');
    change('Description', '  ');
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));

    expect(onUpdate).toHaveBeenCalledWith({
      browseName: '1:Temperature',
      displayName: { text: 'Temperature' },
    });
  });

  it('keeps the locale of an existing description', () => {
    const { onUpdate } = renderActions({
      ...temperature,
      description: { locale: 'de', text: 'Temperatur' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
    expect(onUpdate).toHaveBeenCalledWith(
      expect.objectContaining({ description: { locale: 'de', text: 'Temperatur' } }),
    );
  });

  it('disables saving when the BrowseName has no name part', () => {
    const { onUpdate } = renderActions();
    change('BrowseName', '1:');
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
    fireEvent.submit(screen.getByRole('button', { name: 'Apply' }));
    expect(onUpdate).not.toHaveBeenCalled();
  });

  it('adds a child with the parent namespace prefilled', () => {
    const { onAddChild } = renderActions();
    const name = screen.getByLabelText('Child BrowseName');
    expect(name).toHaveValue('1:');
    expect(screen.getByRole('button', { name: 'Add child' })).toBeDisabled();
    fireEvent.submit(screen.getByRole('button', { name: 'Add child' }));
    expect(onAddChild).not.toHaveBeenCalled();

    change('Child BrowseName', '1:Unit');
    fireEvent.change(screen.getByLabelText('NodeClass'), { target: { value: 'Object' } });
    const childForm = screen.getByRole('form', { name: 'Add child' });
    fireEvent.change(within(childForm).getByLabelText('ReferenceType'), {
      target: { value: 'HasProperty' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Add child' }));

    expect(onAddChild).toHaveBeenCalledWith({
      nodeClass: 'Object',
      browseName: '1:Unit',
      referenceType: 'HasProperty',
    });
    // 追加後は名前欄が名前空間プレフィックスに戻る
    expect(name).toHaveValue('1:');
  });

  it('uses Variable and HasComponent as the default child kind', () => {
    const { onAddChild } = renderActions();
    change('Child BrowseName', '1:Speed');
    fireEvent.click(screen.getByRole('button', { name: 'Add child' }));
    expect(onAddChild).toHaveBeenCalledWith({
      nodeClass: 'Variable',
      browseName: '1:Speed',
      referenceType: 'HasComponent',
    });
  });

  it('leaves the child name empty for namespace 0 parents', () => {
    renderActions({ ...temperature, browseName: 'Objects' });
    expect(screen.getByLabelText('Child BrowseName')).toHaveValue('');
  });

  it('requests deletion', () => {
    const { onDelete } = renderActions();
    fireEvent.click(screen.getByRole('button', { name: 'Delete node' }));
    expect(onDelete).toHaveBeenCalled();
  });

  it('shows its labels in Japanese', () => {
    renderInJapanese(
      <NodeActions
        node={temperature}
        onUpdate={vi.fn()}
        onAddChild={vi.fn()}
        onDelete={vi.fn()}
        onDuplicate={vi.fn()}
        onMove={vi.fn()}
        onChangeNodeId={vi.fn()}
        onRenumber={vi.fn()}
      />,
    );
    expect(screen.getByRole('form', { name: '属性の編集' })).toBeInTheDocument();
    expect(screen.getByLabelText('ロケール')).toBeInTheDocument();
    expect(screen.getByLabelText('子の BrowseName')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '適用' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '子ノードを追加' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'ノードを削除' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'ノードを複製' })).toBeInTheDocument();
    const form = screen.getByRole('form', { name: '別の親へ移動' });
    expect(within(form).getByLabelText('移動先の親')).toBeInTheDocument();
    expect(within(form).getByRole('button', { name: '移動' })).toBeInTheDocument();
  });

  it('adds a child instance of a type chosen from the NodeSet', () => {
    const handlers = {
      onUpdate: vi.fn(),
      onAddChild: vi.fn(),
      onDelete: vi.fn(),
      onDuplicate: vi.fn(),
      onMove: vi.fn(),
      onChangeNodeId: vi.fn(),
      onRenumber: vi.fn(),
    };
    renderInEnglish(<NodeActions node={sampleOverview.nodes[0]} types={types} {...handlers} />);
    const select = screen.getByLabelText('TypeDefinition');
    expect(
      within(select)
        .getAllByRole('option')
        .map((o) => o.textContent),
    ).toEqual(['Default', 'RangeType (ns=1;i=3003)']);
    change('NodeClass', 'Object');
    change('TypeDefinition', 'ns=1;i=3001');
    change('Child BrowseName', '1:Boiler1');
    fireEvent.click(screen.getByRole('button', { name: 'Add child' }));
    expect(handlers.onAddChild).toHaveBeenCalledWith({
      nodeClass: 'Object',
      browseName: '1:Boiler1',
      referenceType: 'HasComponent',
      typeDefinition: 'ns=1;i=3001',
    });
    expect(screen.getByLabelText('TypeDefinition')).toHaveValue('');
    change('NodeClass', 'Method');
    expect(screen.queryByLabelText('TypeDefinition')).toBeNull();
  });

  it('duplicates the node', () => {
    const { onDuplicate } = renderActions();
    fireEvent.click(screen.getByRole('button', { name: 'Duplicate node' }));
    expect(onDuplicate).toHaveBeenCalledTimes(1);
  });

  it('moves the node under another parent', () => {
    const { onMove } = renderActions();
    const form = screen.getByRole('form', { name: 'Move to another parent' });
    const input = within(form).getByLabelText('New parent');
    const list = document.getElementById(input.getAttribute('list') ?? '');
    const options = Array.from(list?.querySelectorAll('option') ?? []);
    expect(options.map((option) => [option.value, option.label])).toEqual([
      ['i=85', 'Objects'],
      ['ns=1;i=1001', 'SampleDevice'],
      ['ns=1;i=1003', 'Unit'],
    ]);

    const submit = within(form).getByRole('button', { name: 'Move' });
    expect(submit).toBeDisabled();
    fireEvent.change(input, { target: { value: ' ns=1;i=1001 ' } });
    fireEvent.change(within(form).getByLabelText('ReferenceType'), {
      target: { value: 'HasProperty' },
    });
    fireEvent.click(submit);
    expect(onMove).toHaveBeenCalledWith({ parent: 'ns=1;i=1001', referenceType: 'HasProperty' });
    expect(
      within(within(form).getByLabelText('ReferenceType')).queryByRole('option', {
        name: 'HasSubtype',
      }),
    ).toBeNull();
  });

  it('offers moving only for instances', () => {
    renderActions(types[0]);
    expect(screen.queryByRole('form', { name: 'Move to another parent' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Duplicate node' })).toBeInTheDocument();
  });

  it('adds an AddIn under the default BrowseName of its type', () => {
    const handlers = {
      onUpdate: vi.fn(),
      onAddChild: vi.fn(),
      onDelete: vi.fn(),
      onDuplicate: vi.fn(),
      onMove: vi.fn(),
      onChangeNodeId: vi.fn(),
      onRenumber: vi.fn(),
    };
    renderInEnglish(<NodeActions node={sampleOverview.nodes[0]} types={types} {...handlers} />);
    const add = screen.getByRole('button', { name: 'Add child' });
    change('NodeClass', 'Object');
    fireEvent.change(
      within(screen.getByRole('form', { name: 'Add child' })).getByLabelText('ReferenceType'),
      { target: { value: 'HasAddIn' } },
    );
    // 型を選ばなければ名前が要る
    expect(add).toBeDisabled();
    change('TypeDefinition', 'ns=1;i=3001');
    expect(screen.getByLabelText('Child BrowseName')).toHaveAttribute(
      'placeholder',
      'Empty: the default name of the type',
    );
    expect(add).toBeEnabled();
    fireEvent.click(add);
    expect(handlers.onAddChild).toHaveBeenCalledWith({
      nodeClass: 'Object',
      referenceType: 'HasAddIn',
      typeDefinition: 'ns=1;i=3001',
    });
  });
});
