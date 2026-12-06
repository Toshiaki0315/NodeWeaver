import { screen, fireEvent } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { DataTypeDefinitionForm } from '../components/DataTypeDefinitionForm';
import type { DataTypeField, DefinitionKind, UANode } from '../types/nodeset';

const statusType: UANode = {
  nodeClass: 'DataType',
  nodeId: 'ns=1;i=3000',
  browseName: '1:StatusType',
  displayName: { text: 'StatusType' },
  references: [],
  isAbstract: false,
};

function field(name: string, change: Partial<DataTypeField> = {}): DataTypeField {
  return {
    name,
    dataType: 'i=24',
    valueRank: -1,
    maxStringLength: 0,
    isOptional: false,
    allowSubTypes: false,
    ...change,
  };
}

const x = field('X', {
  dataType: 'i=11',
  symbolicName: 'x',
  descriptions: [
    { locale: 'en', text: 'Horizontal' },
    { locale: 'de', text: 'Waagerecht' },
  ],
});
const y = field('Y', { dataType: 'Double', valueRank: 1, arrayDimensions: '2', isOptional: true });

function renderForm(kind: DefinitionKind, fields: DataTypeField[] | undefined) {
  const onUpdate = vi.fn();
  renderInEnglish(
    <DataTypeDefinitionForm
      kind={kind}
      fields={fields}
      dataTypes={[statusType]}
      onUpdate={onUpdate}
    />,
  );
  return onUpdate;
}

function change(label: string, value: string) {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

function click(name: string) {
  fireEvent.click(screen.getByRole('button', { name }));
}

describe('DataTypeDefinitionForm', () => {
  it('lists structure fields', () => {
    renderForm('structure', [x, y]);
    expect(screen.getByRole('heading', { name: 'Definition (Structure)' })).toBeInTheDocument();
    expect(screen.getByLabelText('Name 1')).toHaveValue('X');
    expect(screen.getByLabelText('DataType 1')).toHaveValue('Double');
    expect(screen.getByLabelText('Description 1')).toHaveValue('Horizontal');
    expect(screen.getByLabelText('IsOptional 1')).not.toBeChecked();
    expect(screen.getByLabelText('DataType 2')).toHaveValue('Double');
    expect(screen.getByLabelText('ValueRank 2')).toHaveValue('1');
    expect(screen.getByLabelText('ArrayDimensions 2')).toHaveValue('2');
    expect(screen.getByLabelText('IsOptional 2')).toBeChecked();
    expect(screen.queryByLabelText('Value 1')).toBeNull();
    const options = Array.from(document.querySelectorAll('datalist option'));
    expect(options.find((o) => o.getAttribute('value') === 'ns=1;i=3000')).toHaveAttribute(
      'label',
      'StatusType',
    );
  });

  it('applies edited fields and keeps the attributes it does not show', () => {
    const onUpdate = renderForm('structure', [x, y]);
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
    change('Name 1', ' Left ');
    change('Description 1', 'Left edge');
    fireEvent.click(screen.getByLabelText('IsOptional 1'));
    change('ArrayDimensions 2', ' ');
    change('Description 2', 'Vertical');
    click('Apply');
    expect(onUpdate).toHaveBeenCalledWith([
      {
        ...x,
        name: 'Left',
        dataType: 'Double',
        isOptional: true,
        descriptions: [
          { locale: 'en', text: 'Left edge' },
          { locale: 'de', text: 'Waagerecht' },
        ],
      },
      { ...y, arrayDimensions: undefined, descriptions: [{ text: 'Vertical' }] },
    ]);
  });

  it('clears the first description and keeps the translations', () => {
    const onUpdate = renderForm('structure', [x]);
    change('Description 1', '');
    click('Apply');
    expect(onUpdate).toHaveBeenCalledWith([
      { ...x, dataType: 'Double', descriptions: [{ locale: 'de', text: 'Waagerecht' }] },
    ]);
  });

  it('adds, reorders and removes fields', () => {
    const onUpdate = renderForm('union', [x, y]);
    expect(screen.getByRole('heading', { name: 'Definition (Union)' })).toBeInTheDocument();
    expect(screen.queryByLabelText('IsOptional 1')).toBeNull();
    click('Move field 2 up');
    expect(screen.getByLabelText('Name 1')).toHaveValue('Y');
    click('Move field 1 down');
    click('Add field');
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
    change('Name 3', 'Z');
    change('DataType 3', 'Int32');
    click('Remove field 1');
    click('Apply');
    expect(onUpdate).toHaveBeenCalledWith([y, field('Z', { dataType: 'Int32' })]);
  });

  it('edits the values of enumerations', () => {
    const auto = field('Auto', { value: 0 });
    const manual = field('Manual', { value: 1, descriptions: [{ text: 'By hand' }] });
    const onUpdate = renderForm('enumeration', [auto, manual]);
    expect(screen.getByRole('heading', { name: 'Definition (Enumeration)' })).toBeInTheDocument();
    expect(screen.queryByLabelText('DataType 1')).toBeNull();
    expect(screen.getByLabelText('Value 2')).toHaveValue('1');
    expect(screen.getByLabelText('Description 2')).toHaveValue('By hand');
    click('Add field');
    expect(screen.getByLabelText('Value 3')).toHaveValue('2');
    change('Name 3', 'Off');
    change('Value 3', 'x');
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
    change('Value 3', ' 5 ');
    click('Apply');
    expect(onUpdate).toHaveBeenCalledWith([auto, manual, field('Off', { value: 5 })]);
  });

  it('starts an empty definition and numbers option set bits from zero', () => {
    const onUpdate = renderForm('optionSet', undefined);
    expect(screen.getByRole('heading', { name: 'Definition (OptionSet)' })).toBeInTheDocument();
    expect(screen.getByText('No fields')).toBeInTheDocument();
    click('Add field');
    expect(screen.getByLabelText('Value 1')).toHaveValue('0');
    change('Name 1', 'Ready');
    click('Apply');
    expect(onUpdate).toHaveBeenCalledWith([field('Ready', { value: 0 })]);
  });

  it('shows labels in Japanese', () => {
    renderInJapanese(
      <DataTypeDefinitionForm kind="structure" fields={[]} dataTypes={[]} onUpdate={vi.fn()} />,
    );
    expect(screen.getByText('フィールドはありません')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'フィールドを追加' }));
    expect(screen.getByRole('button', { name: 'フィールド 1 を削除' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'フィールド 1 を上へ移動' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'フィールド 1 を下へ移動' })).toBeInTheDocument();
  });
});
