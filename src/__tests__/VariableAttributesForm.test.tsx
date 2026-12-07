import { screen, fireEvent, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { VariableAttributesForm } from '../components/VariableAttributesForm';
import { sampleOverview } from './fixtures';
import type { UANode, ValueView, VariableNode } from '../types/nodeset';

const temperature = sampleOverview.nodes[1] as VariableNode;

const status: UANode = {
  nodeClass: 'DataType',
  nodeId: 'ns=1;i=3000',
  browseName: '1:BoilerStatus',
  displayName: { text: 'BoilerStatus' },
  references: [],
  isAbstract: false,
};

const speedType: VariableNode = {
  nodeClass: 'VariableType',
  nodeId: 'ns=1;i=5',
  browseName: '1:SpeedType',
  displayName: { text: 'SpeedType' },
  references: [],
  dataType: 'Double',
  valueRank: 4,
  isAbstract: false,
};

function renderForm(
  node: VariableNode = temperature,
  value: ValueView | null = { kind: 'scalar', text: '21.5' },
) {
  const onUpdate = vi.fn();
  renderInEnglish(
    <VariableAttributesForm node={node} value={value} dataTypes={[status]} onUpdate={onUpdate} />,
  );
  return onUpdate;
}

function change(label: string, value: string) {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

function accessCheckbox(group: 'AccessLevel' | 'UserAccessLevel', name: string) {
  return within(screen.getByRole('group', { name: group })).getByRole('checkbox', { name });
}

function apply() {
  fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
}

describe('VariableAttributesForm', () => {
  it('prefills the current attributes and value', () => {
    renderForm();
    expect(screen.getByRole('heading', { name: 'Variable attributes' })).toBeInTheDocument();
    expect(screen.getByLabelText('DataType')).toHaveValue('Double');
    expect(screen.getByLabelText('ValueRank')).toHaveValue('-1');
    expect(screen.getByLabelText('ArrayDimensions')).toHaveValue('');
    expect(accessCheckbox('AccessLevel', 'CurrentRead')).toBeChecked();
    expect(accessCheckbox('AccessLevel', 'CurrentWrite')).toBeChecked();
    expect(accessCheckbox('AccessLevel', 'HistoryRead')).not.toBeChecked();
    expect(accessCheckbox('UserAccessLevel', 'CurrentWrite')).not.toBeChecked();
    expect(screen.getByLabelText('Historizing')).not.toBeChecked();
    expect(screen.getByLabelText('Value')).toHaveValue('21.5');
  });

  it('keeps an unchanged value and sends the other attributes', () => {
    const onUpdate = renderForm();
    apply();
    expect(onUpdate).toHaveBeenCalledWith({
      dataType: 'Double',
      valueRank: -1,
      accessLevel: 3,
      userAccessLevel: 1,
      historizing: false,
      value: { kind: 'keep' },
    });
  });

  it('sends edited attributes and a new scalar value', () => {
    const onUpdate = renderForm();
    change('DataType', ' Int32 ');
    change('ValueRank', '-2');
    change('ArrayDimensions', ' 3 ');
    fireEvent.click(accessCheckbox('AccessLevel', 'CurrentWrite'));
    fireEvent.click(accessCheckbox('AccessLevel', 'HistoryRead'));
    fireEvent.click(accessCheckbox('UserAccessLevel', 'CurrentWrite'));
    fireEvent.click(screen.getByLabelText('Historizing'));
    change('Value', '42');
    apply();
    expect(onUpdate).toHaveBeenCalledWith({
      dataType: 'Int32',
      valueRank: -2,
      arrayDimensions: '3',
      accessLevel: 5,
      userAccessLevel: 3,
      historizing: true,
      value: { kind: 'scalar', text: '42' },
    });
  });

  it('clears the value when the field is emptied', () => {
    const onUpdate = renderForm();
    change('Value', '');
    apply();
    expect(onUpdate).toHaveBeenCalledWith(expect.objectContaining({ value: { kind: 'clear' } }));
  });

  it('keeps access bits it does not show', () => {
    const onUpdate = renderForm({ ...temperature, accessLevel: 0x21 } as VariableNode);
    fireEvent.click(accessCheckbox('AccessLevel', 'CurrentWrite'));
    apply();
    expect(onUpdate).toHaveBeenCalledWith(expect.objectContaining({ accessLevel: 0x23 }));
  });

  it('shows values it cannot edit as read-only XML and keeps them', () => {
    const raw = '<ListOfInt32><Int32>1</Int32><Int32>2</Int32></ListOfInt32>';
    const onUpdate = renderForm({ ...temperature, value: raw, valueRank: 2 } as VariableNode, null);
    const value = screen.getByLabelText('Value');
    expect(value).toHaveValue(raw);
    expect(value).toHaveAttribute('readonly');
    expect(
      screen.getByText('Values of this kind cannot be edited here; it is shown as XML'),
    ).toBeInTheDocument();
    apply();
    expect(onUpdate).toHaveBeenCalledWith(expect.objectContaining({ value: { kind: 'keep' } }));
  });

  describe('array values', () => {
    const levels = {
      ...temperature,
      dataType: 'Int32',
      valueRank: 1,
      value: '<ListOfInt32><Int32>1</Int32><Int32>2</Int32></ListOfInt32>',
    } as VariableNode;
    const view: ValueView = { kind: 'array', typeName: 'Int32', items: ['1', '2'] };

    it('edits, adds and removes items', () => {
      const onUpdate = renderForm(levels, view);
      const group = screen.getByRole('group', { name: 'Value (Int32[])' });
      expect(within(group).getByLabelText('Item 1')).toHaveValue('1');
      fireEvent.change(within(group).getByLabelText('Item 2'), { target: { value: '5' } });
      fireEvent.click(within(group).getByRole('button', { name: 'Add item' }));
      fireEvent.change(within(group).getByLabelText('Item 3'), { target: { value: '7' } });
      fireEvent.click(within(group).getByRole('button', { name: 'Remove item 1' }));
      apply();
      expect(onUpdate).toHaveBeenCalledWith(
        expect.objectContaining({ value: { kind: 'array', items: ['5', '7'] } }),
      );
    });

    it('keeps unchanged items and clears the value when unset', () => {
      const onUpdate = renderForm(levels, view);
      apply();
      expect(onUpdate).toHaveBeenLastCalledWith(
        expect.objectContaining({ value: { kind: 'keep' } }),
      );
      fireEvent.click(screen.getByRole('checkbox', { name: 'Set a value' }));
      expect(screen.queryByLabelText('Item 1')).toBeNull();
      apply();
      expect(onUpdate).toHaveBeenLastCalledWith(
        expect.objectContaining({ value: { kind: 'clear' } }),
      );
    });

    it('starts a value from an empty array', () => {
      const onUpdate = renderForm({ ...temperature, valueRank: 1 } as VariableNode, {
        kind: 'array',
        typeName: 'Double',
      });
      const toggle = screen.getByRole('checkbox', { name: 'Set a value' });
      expect(toggle).not.toBeChecked();
      fireEvent.click(toggle);
      expect(screen.getByText('No items')).toBeInTheDocument();
      apply();
      expect(onUpdate).toHaveBeenCalledWith(
        expect.objectContaining({ value: { kind: 'array', items: [] } }),
      );
    });

    it('waits for a new DataType to be applied before editing the value', () => {
      const onUpdate = renderForm(levels, view);
      fireEvent.change(screen.getByLabelText('Item 1'), { target: { value: '9' } });
      change('DataType', 'Double');
      expect(
        screen.getByText('Apply the DataType and ValueRank first to edit this value'),
      ).toBeInTheDocument();
      expect(screen.queryByLabelText('Item 1')).toBeNull();
      apply();
      expect(onUpdate).toHaveBeenCalledWith(
        expect.objectContaining({ dataType: 'Double', value: { kind: 'keep' } }),
      );
    });
  });

  describe('structure values', () => {
    const goal = { ...temperature, dataType: 'ns=1;i=3001' } as VariableNode;
    const view: ValueView = {
      kind: 'structure',
      fields: [
        { name: 'Target', typeName: 'Double', isArray: false },
        { name: 'Label', typeName: 'String', isArray: false },
        { name: 'Steps', typeName: 'Int32', isArray: true },
      ],
      values: [
        { name: 'Target', text: '21.5' },
        { name: 'Label', text: '' },
        { name: 'Steps', items: ['1'] },
      ],
    };

    it('edits each field', () => {
      const onUpdate = renderForm(goal, view);
      expect(screen.getByLabelText('Target (Double)')).toHaveValue('21.5');
      change('Target (Double)', '22');
      change('Label (String)', 'Hot');
      const steps = screen.getByRole('group', { name: 'Steps (Int32[])' });
      fireEvent.click(within(steps).getByRole('button', { name: 'Add item' }));
      fireEvent.change(within(steps).getByLabelText('Item 2'), { target: { value: '2' } });
      apply();
      expect(onUpdate).toHaveBeenCalledWith(
        expect.objectContaining({
          value: {
            kind: 'structure',
            fields: [
              { name: 'Target', text: '22' },
              { name: 'Label', text: 'Hot' },
              { name: 'Steps', items: ['1', '2'] },
            ],
          },
        }),
      );
    });

    it('starts from empty fields when there is no value yet', () => {
      const onUpdate = renderForm(goal, { kind: 'structure', fields: view.fields });
      expect(screen.queryByLabelText('Target (Double)')).toBeNull();
      apply();
      expect(onUpdate).toHaveBeenLastCalledWith(
        expect.objectContaining({ value: { kind: 'keep' } }),
      );
      fireEvent.click(screen.getByRole('checkbox', { name: 'Set a value' }));
      change('Target (Double)', '1');
      apply();
      expect(onUpdate).toHaveBeenLastCalledWith(
        expect.objectContaining({
          value: {
            kind: 'structure',
            fields: [
              { name: 'Target', text: '1' },
              { name: 'Label', text: '' },
              { name: 'Steps', items: [] },
            ],
          },
        }),
      );
    });
  });

  it('suggests built-in and NodeSet data types', () => {
    renderForm();
    const list = document.getElementById(screen.getByLabelText('DataType').getAttribute('list')!);
    const options = Array.from(list!.querySelectorAll('option')).map((o) => [o.value, o.label]);
    expect(options).toContainEqual(['Boolean', '']);
    expect(options).toContainEqual(['DateTime', '']);
    expect(options).toContainEqual(['ns=1;i=3000', 'BoilerStatus']);
  });

  it('edits a variable type without access attributes', () => {
    const onUpdate = renderForm(speedType, null);
    expect(screen.getByRole('heading', { name: 'VariableType attributes' })).toBeInTheDocument();
    expect(screen.queryByRole('group', { name: 'AccessLevel' })).toBeNull();
    expect(screen.queryByLabelText('Historizing')).toBeNull();
    expect(screen.getByLabelText('ValueRank')).toHaveValue('4');
    expect(screen.getByLabelText('Value')).toHaveValue('');
    apply();
    expect(onUpdate).toHaveBeenCalledWith({
      dataType: 'Double',
      valueRank: 4,
      value: { kind: 'keep' },
    });
  });

  it('cannot be applied without a data type', () => {
    const onUpdate = renderForm();
    change('DataType', '  ');
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
    fireEvent.submit(screen.getByRole('form', { name: 'Variable attributes' }));
    expect(onUpdate).not.toHaveBeenCalled();
  });

  it('shows its labels in Japanese', () => {
    renderInJapanese(
      <VariableAttributesForm
        node={{ ...temperature, value: '<X/>' } as VariableNode}
        value={null}
        dataTypes={[]}
        onUpdate={vi.fn()}
      />,
    );
    expect(screen.getByRole('heading', { name: 'Variable の属性' })).toBeInTheDocument();
    expect(screen.getByLabelText('DataType')).toBeInTheDocument();
    expect(
      screen.getByText('この種類の値はここでは編集できません（XML のまま表示しています）'),
    ).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '適用' })).toBeInTheDocument();
  });

  it('shows the array editor in Japanese', () => {
    renderInJapanese(
      <VariableAttributesForm
        node={{ ...temperature, valueRank: 1 } as VariableNode}
        value={{ kind: 'array', typeName: 'Int32', items: ['1'] }}
        dataTypes={[]}
        onUpdate={vi.fn()}
      />,
    );
    expect(screen.getByRole('checkbox', { name: '値を設定する' })).toBeChecked();
    expect(screen.getByLabelText('要素 1')).toHaveValue('1');
    expect(screen.getByRole('button', { name: '要素を追加' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '要素 1 を削除' })).toBeInTheDocument();
  });
});
