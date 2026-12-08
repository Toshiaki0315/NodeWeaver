import { useId, useState, type FormEvent } from 'react';
import { EVENT_NOTIFIER_BITS } from './format';
import { useI18n } from '../i18n/I18nProvider';

interface EventNotifierFormProps {
  eventNotifier: number;
  onUpdate: (eventNotifier: number) => void;
}

/** Object の EventNotifier をビットごとに選ぶ。ノードや内容が変わったら親が key で作り直す */
export function EventNotifierForm({ eventNotifier, onUpdate }: EventNotifierFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [value, setValue] = useState(eventNotifier);
  const changed = value !== eventNotifier;

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (changed) {
      onUpdate(value);
    }
  };

  return (
    <form
      className="variable-attributes event-notifier"
      onSubmit={handleSubmit}
      aria-labelledby={`${id}-heading`}
    >
      <h3 id={`${id}-heading`}>EventNotifier</h3>
      {EVENT_NOTIFIER_BITS.map(([bit, name]) => (
        <label key={bit} className="checkbox">
          <input
            type="checkbox"
            checked={(value & bit) !== 0}
            onChange={() => setValue(value ^ bit)}
          />
          {name}
        </label>
      ))}
      <button type="submit" disabled={!changed}>
        {t.apply}
      </button>
    </form>
  );
}

interface ExecutableFormProps {
  executable: boolean;
  onUpdate: (executable: boolean) => void;
}

/** Method を実行できるか（Executable）を選ぶ。ノードや内容が変わったら親が key で作り直す */
export function ExecutableForm({ executable, onUpdate }: ExecutableFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [value, setValue] = useState(executable);
  const changed = value !== executable;

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (changed) {
      onUpdate(value);
    }
  };

  return (
    <form
      className="variable-attributes method-attributes"
      onSubmit={handleSubmit}
      aria-labelledby={`${id}-heading`}
    >
      <h3 id={`${id}-heading`}>{t.methodAttributes}</h3>
      <label className="checkbox">
        <input type="checkbox" checked={value} onChange={(e) => setValue(e.target.checked)} />
        Executable
      </label>
      <button type="submit" disabled={!changed}>
        {t.apply}
      </button>
    </form>
  );
}
