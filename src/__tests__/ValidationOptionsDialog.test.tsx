import { fireEvent, screen, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { ValidationOptionsDialog } from '../components/ValidationOptionsDialog';
import { VALIDATION_RULES, type ValidationOptions } from '../types/nodeset';

const defaults: ValidationOptions = {
  rules: VALIDATION_RULES.map((rule) => ({
    rule,
    enabled: true,
    // ModellingRule の欠落だけは初めから警告
    severity: rule === 'missingModellingRule' ? 'warning' : 'error',
  })),
};

function renderDialog(options: ValidationOptions = defaults, error?: string) {
  const onApply = vi.fn();
  const onClose = vi.fn();
  renderInEnglish(
    <ValidationOptionsDialog
      options={options}
      error={error}
      onApply={onApply}
      onClose={onClose}
    />,
  );
  return {
    dialog: screen.getByRole('dialog', { name: 'Validation settings' }),
    onApply,
    onClose,
  };
}

describe('ValidationOptionsDialog', () => {
  it('lists every check with whether it runs and its severity', () => {
    const { dialog } = renderDialog();
    const rows = within(dialog).getAllByRole('row');
    expect(rows).toHaveLength(VALIDATION_RULES.length + 1);
    expect(rows[1]).toHaveTextContent('Duplicate NodeIds');
    expect(within(dialog).getByRole('checkbox', { name: 'Run Duplicate NodeIds' })).toBeChecked();
    expect(
      within(dialog).getByRole('combobox', { name: 'Severity of Duplicate NodeIds' }),
    ).toHaveValue('error');
    // 何も変えていなければ適用できない
    expect(within(dialog).getByRole('button', { name: 'Apply' })).toBeDisabled();
  });

  it('applies the chosen checks and severities', () => {
    const { dialog, onApply } = renderDialog();
    fireEvent.click(within(dialog).getByRole('checkbox', { name: 'Run References to missing nodes' }));
    expect(
      within(dialog).getByRole('combobox', { name: 'Severity of References to missing nodes' }),
    ).toBeDisabled();
    fireEvent.change(
      within(dialog).getByRole('combobox', { name: 'Severity of Missing type definitions' }),
      { target: { value: 'warning' } },
    );
    fireEvent.click(within(dialog).getByRole('button', { name: 'Apply' }));
    const applied = onApply.mock.calls[0][0] as ValidationOptions;
    expect(applied.rules[1]).toEqual({
      rule: 'unresolvedReference',
      enabled: false,
      severity: 'error',
    });
    expect(applied.rules[2]).toEqual({
      rule: 'missingTypeDefinition',
      enabled: true,
      severity: 'warning',
    });
  });

  it('restores the defaults and closes', () => {
    const changed: ValidationOptions = {
      rules: defaults.rules.map((setting) => ({ ...setting, enabled: false })),
    };
    const { dialog, onApply, onClose } = renderDialog(changed, 'Failed');
    expect(within(dialog).getByRole('alert')).toHaveTextContent('Failed');
    fireEvent.click(within(dialog).getByRole('button', { name: 'Restore defaults' }));
    expect(within(dialog).getByRole('checkbox', { name: 'Run Duplicate NodeIds' })).toBeChecked();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Apply' }));
    expect(onApply).toHaveBeenCalledWith(defaults);
    fireEvent.keyDown(dialog, { key: 'Escape' });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('names the checks in Japanese', () => {
    renderInJapanese(
      <ValidationOptionsDialog options={defaults} onApply={vi.fn()} onClose={vi.fn()} />,
    );
    const dialog = screen.getByRole('dialog', { name: '検証の設定' });
    expect(within(dialog).getByRole('checkbox', { name: '子の BrowseName の重複 を実行する' })).toBeChecked();
    expect(within(dialog).getAllByRole('option', { name: '警告' })).toHaveLength(VALIDATION_RULES.length);
  });
});
