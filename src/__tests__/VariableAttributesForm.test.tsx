import { screen, fireEvent, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { VariableAttributesForm } from '../components/VariableAttributesForm';
import { sampleOverview } from './fixtures';
import type { TypeLayout, UANode, Value, ValueView, VariableNode } from '../types/nodeset';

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

const int32: TypeLayout = { kind: 'scalar', typeName: 'Int32' };
const double: TypeLayout = { kind: 'scalar', typeName: 'Double' };
const mode: TypeLayout = {
  kind: 'enum',
  name: 'Mode',
  choices: [
    { name: 'Manual', value: 0 },
    { name: 'Auto', value: 1 },
  ],
};
const range: TypeLayout = {
  kind: 'structure',
  name: 'Range',
  fields: [
    { name: 'Low', optional: false, isArray: false, layout: double },
    { name: 'High', optional: false, isArray: false, layout: double },
  ],
};
const setpoint: TypeLayout = {
  kind: 'structure',
  name: 'Setpoint',
  fields: [
    { name: 'Target', optional: false, isArray: false, layout: double },
    {
      name: 'Note',
      optional: true,
      isArray: false,
      layout: { kind: 'scalar', typeName: 'String' },
    },
    { name: 'Steps', optional: false, isArray: true, layout: int32 },
    { name: 'Mode', optional: false, isArray: false, layout: mode },
    { name: 'Limits', optional: true, isArray: false, layout: range },
    { name: 'Bands', optional: false, isArray: true, layout: range },
  ],
};

function text(text: string): Value {
  return { kind: 'scalar', text };
}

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

  it('keeps the highest access bit as an unsigned number', () => {
    const onUpdate = renderForm({ ...temperature, accessLevel: 0x80000401 } as VariableNode);
    fireEvent.click(accessCheckbox('AccessLevel', 'CurrentWrite'));
    apply();
    expect(onUpdate).toHaveBeenLastCalledWith(
      expect.objectContaining({ accessLevel: 0x80000403 }),
    );
    fireEvent.click(accessCheckbox('AccessLevel', 'CurrentRead'));
    apply();
    expect(onUpdate).toHaveBeenLastCalledWith(
      expect.objectContaining({ accessLevel: 0x80000402 }),
    );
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
    const view: ValueView = {
      kind: 'typed',
      layout: int32,
      rank: 'array',
      value: { kind: 'array', items: [text('1'), text('2')] },
    };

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
        expect.objectContaining({
          value: { kind: 'typed', value: { kind: 'array', items: [text('5'), text('7')] } },
        }),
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
        kind: 'typed',
        layout: { kind: 'scalar', typeName: 'Double' },
        rank: 'array',
      });
      const toggle = screen.getByRole('checkbox', { name: 'Set a value' });
      expect(toggle).not.toBeChecked();
      fireEvent.click(toggle);
      expect(screen.getByText('No items')).toBeInTheDocument();
      apply();
      expect(onUpdate).toHaveBeenCalledWith(
        expect.objectContaining({ value: { kind: 'typed', value: { kind: 'array', items: [] } } }),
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

  describe('enumeration values', () => {
    const modeNode = { ...temperature, dataType: 'ns=1;i=3002', value: '<Int32>1</Int32>' };

    it('chooses a value by name', () => {
      const onUpdate = renderForm(modeNode as VariableNode, {
        kind: 'typed',
        layout: mode,
        rank: 'scalar',
        value: text('1'),
      });
      const select = screen.getByLabelText('Value (Mode)');
      expect(select).toHaveValue('1');
      expect(
        within(select)
          .getAllByRole('option')
          .map((o) => o.textContent),
      ).toEqual(['Manual (0)', 'Auto (1)']);
      fireEvent.change(select, { target: { value: '0' } });
      apply();
      expect(onUpdate).toHaveBeenCalledWith(
        expect.objectContaining({ value: { kind: 'typed', value: text('0') } }),
      );
    });

    it('starts from the first choice', () => {
      const onUpdate = renderForm({ ...temperature, dataType: 'ns=1;i=3002' } as VariableNode, {
        kind: 'typed',
        layout: mode,
        rank: 'scalar',
      });
      fireEvent.click(screen.getByRole('checkbox', { name: 'Set a value' }));
      expect(screen.getByLabelText('Value (Mode)')).toHaveValue('0');
      apply();
      expect(onUpdate).toHaveBeenCalledWith(
        expect.objectContaining({ value: { kind: 'typed', value: text('0') } }),
      );
    });
  });

  describe('structure values', () => {
    const goal = { ...temperature, dataType: 'ns=1;i=3001' } as VariableNode;
    const view: ValueView = {
      kind: 'typed',
      layout: setpoint,
      rank: 'scalar',
      value: {
        kind: 'structure',
        fields: [
          text('21.5'),
          null,
          { kind: 'array', items: [text('1')] },
          text('1'),
          null,
          { kind: 'array', items: [] },
        ],
      },
    };

    it('edits plain, optional, nested and array fields', () => {
      const onUpdate = renderForm(goal, view);
      const value = screen.getByRole('group', { name: 'Value (Setpoint)' });
      expect(within(value).getByLabelText('Target (Double)')).toHaveValue('21.5');
      fireEvent.change(within(value).getByLabelText('Mode (Mode)'), { target: { value: '0' } });

      const includeNote = screen.getByRole('checkbox', { name: 'Include Note' });
      expect(includeNote).not.toBeChecked();
      expect(screen.queryByLabelText('Note (String)')).toBeNull();
      fireEvent.click(includeNote);
      change('Note (String)', 'Hot');

      const steps = screen.getByRole('group', { name: 'Steps (Int32[])' });
      fireEvent.click(within(steps).getByRole('button', { name: 'Add item' }));
      fireEvent.change(within(steps).getByLabelText('Item 2'), { target: { value: '2' } });

      fireEvent.click(screen.getByRole('checkbox', { name: 'Include Limits' }));
      const limits = screen.getByRole('group', { name: 'Limits (Range)' });
      fireEvent.change(within(limits).getByLabelText('Low (Double)'), { target: { value: '1' } });

      const bands = screen.getByRole('group', { name: 'Bands (Range[])' });
      fireEvent.click(within(bands).getByRole('button', { name: 'Add item' }));
      const band = within(bands).getByRole('group', { name: 'Item 1' });
      fireEvent.change(within(band).getByLabelText('High (Double)'), { target: { value: '9' } });

      apply();
      expect(onUpdate).toHaveBeenCalledWith(
        expect.objectContaining({
          value: {
            kind: 'typed',
            value: {
              kind: 'structure',
              fields: [
                text('21.5'),
                text('Hot'),
                { kind: 'array', items: [text('1'), text('2')] },
                text('0'),
                { kind: 'structure', fields: [text('1'), text('')] },
                { kind: 'array', items: [{ kind: 'structure', fields: [text(''), text('9')] }] },
              ],
            },
          },
        }),
      );
    });

    it('leaves out an optional field again when it is unchecked', () => {
      const onUpdate = renderForm(goal, view);
      const includeNote = screen.getByRole('checkbox', { name: 'Include Note' });
      fireEvent.click(includeNote);
      change('Note (String)', 'Hot');
      fireEvent.click(includeNote);
      expect(screen.queryByLabelText('Note (String)')).toBeNull();
      apply();
      expect(onUpdate).toHaveBeenCalledWith(expect.objectContaining({ value: { kind: 'keep' } }));
    });

    it('starts from default fields when there is no value yet', () => {
      const onUpdate = renderForm(goal, { kind: 'typed', layout: setpoint, rank: 'scalar' });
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
            kind: 'typed',
            value: {
              kind: 'structure',
              fields: [
                text('1'),
                null,
                { kind: 'array', items: [] },
                text('0'),
                null,
                { kind: 'array', items: [] },
              ],
            },
          },
        }),
      );
    });
  });

  describe('multi-dimensional array values', () => {
    const grid = { ...temperature, dataType: 'Int32', valueRank: 2 } as VariableNode;
    const view: ValueView = {
      kind: 'typed',
      layout: int32,
      rank: 'matrix',
      value: {
        kind: 'matrix',
        dimensions: [2, 2],
        items: [text('1'), text('2'), text('3'), text('4')],
      },
    };

    it('edits items by position and keeps them when resized', () => {
      const onUpdate = renderForm({ ...grid, value: '<Matrix/>' } as VariableNode, view);
      const group = screen.getByRole('group', { name: 'Value (Int32[,])' });
      expect(within(group).getByLabelText('Dimension 1')).toHaveValue(2);
      expect(within(group).getByLabelText('[0, 1]')).toHaveValue('2');
      fireEvent.change(within(group).getByLabelText('[1, 0]'), { target: { value: '30' } });
      fireEvent.change(within(group).getByLabelText('Dimension 2'), { target: { value: '3' } });
      expect(within(group).getByLabelText('[1, 0]')).toHaveValue('30');
      expect(within(group).getByLabelText('[1, 2]')).toHaveValue('');
      apply();
      expect(onUpdate).toHaveBeenCalledWith(
        expect.objectContaining({
          value: {
            kind: 'typed',
            value: {
              kind: 'matrix',
              dimensions: [2, 3],
              items: [text('1'), text('2'), text(''), text('30'), text('4'), text('')],
            },
          },
        }),
      );
    });

    it('keeps the items while a size is being typed', () => {
      renderForm({ ...grid, value: '<Matrix/>' } as VariableNode, view);
      // 2 → 12 と入力する途中で、一度 1 や空になる
      change('Dimension 1', '1');
      expect(screen.queryByLabelText('[1, 0]')).toBeNull();
      change('Dimension 1', '');
      change('Dimension 2', '3');
      change('Dimension 1', '12');
      expect(screen.getByLabelText('[0, 1]')).toHaveValue('2');
      expect(screen.getByLabelText('[1, 0]')).toHaveValue('3');
      expect(screen.getByLabelText('[1, 1]')).toHaveValue('4');
      expect(screen.getByLabelText('[11, 2]')).toHaveValue('');
    });

    it('keeps an item edited after the matrix was made smaller', () => {
      renderForm({ ...grid, value: '<Matrix/>' } as VariableNode, view);
      change('Dimension 1', '1');
      change('[0, 1]', '20');
      change('Dimension 1', '2');
      expect(screen.getByLabelText('[0, 1]')).toHaveValue('20');
    });

    it('treats an invalid size as zero', () => {
      const onUpdate = renderForm({ ...grid, value: '<Matrix/>' } as VariableNode, view);
      change('Dimension 1', '');
      expect(screen.queryByLabelText('[0, 0]')).toBeNull();
      apply();
      expect(onUpdate).toHaveBeenCalledWith(
        expect.objectContaining({
          value: { kind: 'typed', value: { kind: 'matrix', dimensions: [0, 2], items: [] } },
        }),
      );
    });

    it('starts from the ArrayDimensions of the node', () => {
      const onUpdate = renderForm({ ...grid, arrayDimensions: '2,1' } as VariableNode, {
        kind: 'typed',
        layout: int32,
        rank: 'matrix',
      });
      fireEvent.click(screen.getByRole('checkbox', { name: 'Set a value' }));
      change('[1, 0]', '5');
      apply();
      expect(onUpdate).toHaveBeenCalledWith(
        expect.objectContaining({
          value: {
            kind: 'typed',
            value: { kind: 'matrix', dimensions: [2, 1], items: [text(''), text('5')] },
          },
        }),
      );
    });

    it('refuses a size with too many items in total', () => {
      const onUpdate = renderForm({ ...grid, value: '<Matrix/>' } as VariableNode, view);
      const inputs = () => document.querySelectorAll('.value-items input').length;
      const message = () => document.querySelector('.value-items [role="alert"]')?.textContent;
      expect(inputs()).toBe(2 + 4);
      expect(message()).toBeUndefined();
      change('Dimension 2', '501');
      expect(inputs()).toBe(2 + 4);
      expect(message()).toContain('up to 1000 items');
      expect(screen.getByLabelText('Dimension 2')).toHaveValue(2);
      // 収まる大きさにすると、元の要素を残したまま変わる
      change('Dimension 2', '3');
      expect(message()).toBeUndefined();
      change('Dimension 2', '2');
      apply();
      expect(onUpdate).toHaveBeenCalledWith(expect.objectContaining({ value: { kind: 'keep' } }));
    });

    it('does not offer to edit a matrix with too many items', () => {
      const items = Array.from({ length: 1001 }, (_, i) => text(String(i)));
      const onUpdate = renderForm({ ...grid, value: '<Matrix/>' } as VariableNode, {
        ...view,
        value: { kind: 'matrix', dimensions: [7, 143], items },
      });
      const group = document.querySelector('.value-items');
      expect(group?.querySelectorAll('input')).toHaveLength(0);
      expect(group?.textContent).toContain('7 × 143');
      apply();
      expect(onUpdate).toHaveBeenCalledWith(expect.objectContaining({ value: { kind: 'keep' } }));
    });

    it('starts from an empty matrix when the ArrayDimensions make too many items', () => {
      renderForm({ ...grid, valueRank: 3, arrayDimensions: '1000,1000,1000' } as VariableNode, {
        kind: 'typed',
        layout: int32,
        rank: 'matrix',
      });
      fireEvent.click(screen.getByRole('checkbox', { name: 'Set a value' }));
      for (const axis of [1, 2, 3]) {
        expect(screen.getByLabelText(`Dimension ${axis}`)).toHaveValue(0);
      }
    });

    it('starts from an empty matrix without usable ArrayDimensions', () => {
      const onUpdate = renderForm({ ...grid, valueRank: 0, arrayDimensions: '2' } as VariableNode, {
        kind: 'typed',
        layout: int32,
        rank: 'matrix',
      });
      fireEvent.click(screen.getByRole('checkbox', { name: 'Set a value' }));
      expect(screen.getByLabelText('Dimension 1')).toHaveValue(0);
      apply();
      expect(onUpdate).toHaveBeenCalledWith(
        expect.objectContaining({
          value: { kind: 'typed', value: { kind: 'matrix', dimensions: [0, 0], items: [] } },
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
        value={{
          kind: 'typed',
          layout: int32,
          rank: 'array',
          value: { kind: 'array', items: [text('1')] },
        }}
        dataTypes={[]}
        onUpdate={vi.fn()}
      />,
    );
    expect(screen.getByRole('checkbox', { name: '値を設定する' })).toBeChecked();
    expect(screen.getByLabelText('要素 1')).toHaveValue('1');
    expect(screen.getByRole('button', { name: '要素を追加' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '要素 1 を削除' })).toBeInTheDocument();
  });

  it('shows the structure and matrix editors in Japanese', () => {
    const { unmount } = renderInJapanese(
      <VariableAttributesForm
        node={temperature}
        value={{ kind: 'typed', layout: setpoint, rank: 'scalar' }}
        dataTypes={[]}
        onUpdate={vi.fn()}
      />,
    );
    fireEvent.click(screen.getByRole('checkbox', { name: '値を設定する' }));
    expect(screen.getByRole('checkbox', { name: 'Note を含める' })).not.toBeChecked();
    unmount();
    renderInJapanese(
      <VariableAttributesForm
        node={{ ...temperature, valueRank: 2 } as VariableNode}
        value={{ kind: 'typed', layout: int32, rank: 'matrix' }}
        dataTypes={[]}
        onUpdate={vi.fn()}
      />,
    );
    fireEvent.click(screen.getByRole('checkbox', { name: '値を設定する' }));
    expect(screen.getByLabelText('次元 2')).toHaveValue(0);
    fireEvent.change(screen.getByLabelText('次元 1'), { target: { value: '1001' } });
    fireEvent.change(screen.getByLabelText('次元 2'), { target: { value: '1' } });
    expect(screen.getByRole('alert')).toHaveTextContent('1000 個まで');
  });
});
