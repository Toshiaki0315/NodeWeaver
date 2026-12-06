import { screen, fireEvent, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { VariableAttributesForm } from '../components/VariableAttributesForm';
import { sampleOverview } from './fixtures';
import type { UANode, VariableNode } from '../types/nodeset';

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

function renderForm(node: VariableNode = temperature, scalarValue: string | null = '21.5') {
  const onUpdate = vi.fn();
  renderInEnglish(
    <VariableAttributesForm
      node={node}
      scalarValue={scalarValue}
      dataTypes={[status]}
      onUpdate={onUpdate}
    />,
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
    const raw = '<ListOfInt32><Int32>1</Int32></ListOfInt32>';
    const onUpdate = renderForm({ ...temperature, value: raw } as VariableNode, null);
    const value = screen.getByLabelText('Value');
    expect(value).toHaveValue(raw);
    expect(value).toHaveAttribute('readonly');
    expect(
      screen.getByText(
        'This value is not a scalar of a built-in type, so it cannot be edited here',
      ),
    ).toBeInTheDocument();
    apply();
    expect(onUpdate).toHaveBeenCalledWith(expect.objectContaining({ value: { kind: 'keep' } }));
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
        scalarValue={null}
        dataTypes={[]}
        onUpdate={vi.fn()}
      />,
    );
    expect(screen.getByRole('heading', { name: 'Variable の属性' })).toBeInTheDocument();
    expect(screen.getByLabelText('DataType')).toBeInTheDocument();
    expect(
      screen.getByText('この値は組み込み型のスカラーではないため、ここでは編集できません'),
    ).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '適用' })).toBeInTheDocument();
  });
});
