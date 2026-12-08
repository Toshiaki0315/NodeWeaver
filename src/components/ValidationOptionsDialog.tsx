import { useId, useState, type KeyboardEvent } from 'react';
import {
  VALIDATION_RULES,
  type RuleSetting,
  type Severity,
  type ValidationOptions,
} from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

interface ValidationOptionsDialogProps {
  /** 今の設定 */
  options: ValidationOptions;
  /** 前回の適用に失敗した理由 */
  error?: string;
  onApply: (options: ValidationOptions) => void;
  onClose: () => void;
}

const SEVERITIES: Severity[] = ['error', 'warning'];

/** 初めの設定（すべて実行する。ModellingRule の欠落だけ警告で、ほかはエラー。Rust 側 `RuleSetting::default_for` と同じ） */
const DEFAULT_RULES: RuleSetting[] = VALIDATION_RULES.map((rule) => ({
  rule,
  enabled: true,
  severity: rule === 'missingModellingRule' ? 'warning' : 'error',
}));

/** 検証の項目ごとに、実行するかどうかと重要度を選ぶダイアログ */
export function ValidationOptionsDialog({
  options,
  error,
  onApply,
  onClose,
}: ValidationOptionsDialogProps) {
  const id = useId();
  const { t } = useI18n();
  const [rules, setRules] = useState<RuleSetting[]>(options.rules);
  const changed = JSON.stringify(rules) !== JSON.stringify(options.rules);

  const update = (index: number, change: Partial<RuleSetting>) =>
    setRules((current) =>
      current.map((setting, i) => (i === index ? { ...setting, ...change } : setting)),
    );

  const handleKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      onClose();
    }
  };

  return (
    <div className="dialog-backdrop">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={`${id}-title`}
        className="dialog validation-options-dialog"
        onKeyDown={handleKeyDown}
      >
        <h2 id={`${id}-title`}>{t.validationOptionsTitle}</h2>
        <p className="dialog-help">{t.validationOptionsHelp}</p>
        <table>
          <thead>
            <tr>
              <th>{t.validationRuleColumn}</th>
              <th>{t.validationRunColumn}</th>
              <th>{t.validationSeverityColumn}</th>
            </tr>
          </thead>
          <tbody>
            {rules.map((setting, index) => {
              const name = t.validationRules[setting.rule];
              return (
                <tr key={setting.rule}>
                  <td>{name}</td>
                  <td>
                    <input
                      type="checkbox"
                      aria-label={t.runRule(name)}
                      checked={setting.enabled}
                      onChange={(event) => update(index, { enabled: event.target.checked })}
                    />
                  </td>
                  <td>
                    <select
                      aria-label={t.ruleSeverity(name)}
                      value={setting.severity}
                      disabled={!setting.enabled}
                      onChange={(event) =>
                        update(index, { severity: event.target.value as Severity })
                      }
                    >
                      {SEVERITIES.map((severity) => (
                        <option key={severity} value={severity}>
                          {t.severities[severity]}
                        </option>
                      ))}
                    </select>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
        {error && (
          <p role="alert" className="error-text">
            {error}
          </p>
        )}
        <div className="dialog-buttons">
          <button type="button" disabled={!changed} onClick={() => onApply({ rules })}>
            {t.apply}
          </button>
          <button type="button" onClick={() => setRules(DEFAULT_RULES)}>
            {t.restoreDefaults}
          </button>
          <button type="button" onClick={onClose}>
            {t.close}
          </button>
        </div>
      </div>
    </div>
  );
}
