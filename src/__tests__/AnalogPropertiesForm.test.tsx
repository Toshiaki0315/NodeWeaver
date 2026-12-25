import { screen, fireEvent, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { AnalogPropertiesForm } from '../components/AnalogPropertiesForm';
import type { AnalogView, EuInformation } from '../types/nodeset';

const UNECE = 'http://www.opcfoundation.org/UA/units/un/cefact';

function unit(unitId: number, symbol: string, name: string): EuInformation {
  return {
    namespaceUri: UNECE,
    unitId,
    displayName: { locale: 'en', text: symbol },
    description: { locale: 'en', text: name },
  };
}

const celsius = unit(4408652, '°C', 'degree Celsius');
const kelvin = unit(4932940, 'K', 'kelvin');
const bar = unit(4342098, 'bar', 'bar [unit of pressure]');
const units = [celsius, kelvin, bar];

describe('AnalogPropertiesForm', () => {
  it('chooses a unit found by its symbol or name', () => {
    const onUpdate = vi.fn();
    renderInEnglish(<AnalogPropertiesForm view={{}} units={units} onUpdate={onUpdate} />);
    const select = screen.getByLabelText('EngineeringUnits');
    expect(within(select).getAllByRole('option')).toHaveLength(4);

    fireEvent.change(screen.getByLabelText('Search units'), { target: { value: 'KEL' } });
    expect(within(select).getAllByRole('option').map((o) => o.textContent)).toEqual([
      'None',
      'K — kelvin',
    ]);
    fireEvent.change(select, { target: { value: `${UNECE}|4932940` } });
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
    expect(onUpdate).toHaveBeenCalledWith({ engineeringUnits: kelvin });
  });

  it('keeps the current unit even when it is not in the list', () => {
    const custom = unit(1, 'xyz', 'custom unit');
    renderInEnglish(
      <AnalogPropertiesForm view={{ engineeringUnits: custom }} units={units} onUpdate={vi.fn()} />,
    );
    const select = screen.getByLabelText('EngineeringUnits');
    expect(select).toHaveValue(`${UNECE}|1`);
    fireEvent.change(screen.getByLabelText('Search units'), { target: { value: 'bar' } });
    expect(within(select).getAllByRole('option').map((o) => o.textContent)).toEqual([
      'None',
      'xyz — custom unit',
      'bar — bar [unit of pressure]',
    ]);
  });

  it('edits the ranges and keeps the unit', () => {
    const onUpdate = vi.fn();
    renderInEnglish(
      <AnalogPropertiesForm
        view={{ engineeringUnits: celsius, euRange: { low: 0, high: 100 } }}
        units={units}
        onUpdate={onUpdate}
      />,
    );
    const apply = screen.getByRole('button', { name: 'Apply' });
    expect(apply).toBeDisabled();
    const eu = screen.getByRole('group', { name: 'EURange' });
    expect(within(eu).getByLabelText('Set EURange')).toBeChecked();
    fireEvent.change(within(eu).getByLabelText('High'), { target: { value: '120.5' } });

    const instrument = screen.getByRole('group', { name: 'InstrumentRange' });
    expect(within(instrument).getByLabelText('Low')).toBeDisabled();
    fireEvent.click(within(instrument).getByLabelText('Set InstrumentRange'));
    fireEvent.change(within(instrument).getByLabelText('Low'), { target: { value: '-50' } });
    fireEvent.change(within(instrument).getByLabelText('High'), { target: { value: '200' } });

    fireEvent.click(apply);
    expect(onUpdate).toHaveBeenCalledWith({
      engineeringUnits: celsius,
      euRange: { low: 0, high: 120.5 },
      instrumentRange: { low: -50, high: 200 },
    });
  });

  it('removes a range and a unit', () => {
    const onUpdate = vi.fn();
    renderInEnglish(
      <AnalogPropertiesForm
        view={{ engineeringUnits: celsius, euRange: { low: 0, high: 100 } }}
        units={units}
        onUpdate={onUpdate}
      />,
    );
    fireEvent.change(screen.getByLabelText('EngineeringUnits'), { target: { value: '' } });
    fireEvent.click(screen.getByLabelText('Set EURange'));
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
    expect(onUpdate).toHaveBeenCalledWith({});
  });

  it('keeps the unit chosen before the search changes', () => {
    const onUpdate = vi.fn();
    renderInEnglish(
      <AnalogPropertiesForm view={{ engineeringUnits: celsius }} units={units} onUpdate={onUpdate} />,
    );
    const select = screen.getByLabelText('EngineeringUnits');
    fireEvent.change(select, { target: { value: `${UNECE}|4932940` } });
    fireEvent.change(screen.getByLabelText('Search units'), { target: { value: 'bar' } });
    expect(select).toHaveValue(`${UNECE}|4932940`);
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
    expect(onUpdate).toHaveBeenCalledWith({ engineeringUnits: kelvin });
  });

  describe('properties whose value is missing or unreadable', () => {
    const view = { unreadable: ['engineeringUnits', 'euRange', 'instrumentRange'] } as AnalogView;

    it('keeps them unless they are changed', () => {
      const onUpdate = vi.fn();
      renderInEnglish(<AnalogPropertiesForm view={view} units={units} onUpdate={onUpdate} />);
      const apply = screen.getByRole('button', { name: 'Apply' });
      expect(apply).toBeDisabled();
      expect(screen.getByLabelText('EngineeringUnits')).toHaveDisplayValue('Keep as is');
      const eu = screen.getByRole('group', { name: 'EURange' });
      expect(within(eu).getByLabelText('Set EURange')).toBeChecked();
      expect(within(eu).getByText(/no value/)).toBeInTheDocument();

      fireEvent.change(within(eu).getByLabelText('Low'), { target: { value: '1' } });
      expect(apply).toBeDisabled();
      fireEvent.change(within(eu).getByLabelText('High'), { target: { value: '2' } });
      fireEvent.click(apply);
      expect(onUpdate).toHaveBeenCalledWith({
        euRange: { low: 1, high: 2 },
        keep: ['engineeringUnits', 'instrumentRange'],
      });
    });

    it('removes them when they are turned off', () => {
      const onUpdate = vi.fn();
      renderInEnglish(<AnalogPropertiesForm view={view} units={units} onUpdate={onUpdate} />);
      fireEvent.click(screen.getByLabelText('Set EURange'));
      fireEvent.change(screen.getByLabelText('EngineeringUnits'), { target: { value: '' } });
      fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
      expect(onUpdate).toHaveBeenCalledWith({ keep: ['instrumentRange'] });
    });
  });

  it('cannot apply a range that is not a number or whose low is above high', () => {
    renderInEnglish(
      <AnalogPropertiesForm view={{ euRange: { low: 0, high: 100 } }} units={units} onUpdate={vi.fn()} />,
    );
    const eu = screen.getByRole('group', { name: 'EURange' });
    const apply = screen.getByRole('button', { name: 'Apply' });
    fireEvent.change(within(eu).getByLabelText('Low'), { target: { value: 'abc' } });
    expect(apply).toBeDisabled();
    fireEvent.change(within(eu).getByLabelText('Low'), { target: { value: '200' } });
    expect(apply).toBeDisabled();
    fireEvent.change(within(eu).getByLabelText('Low'), { target: { value: '10' } });
    expect(apply).toBeEnabled();
  });

  it('is labelled in Japanese', () => {
    renderInJapanese(<AnalogPropertiesForm view={{}} units={units} onUpdate={vi.fn()} />);
    expect(screen.getByRole('form', { name: 'アナログ値のプロパティ' })).toBeInTheDocument();
    expect(screen.getByLabelText('単位を検索')).toBeInTheDocument();
    expect(screen.getByLabelText('EURange を設定する')).not.toBeChecked();
  });
});
