import { useId, useMemo, useState, type FormEvent } from 'react';
import type { AnalogView, EuInformation, Range } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

interface AnalogPropertiesFormProps {
  view: AnalogView;
  /** 選べる単位（UNECE） */
  units: EuInformation[];
  onUpdate: (update: AnalogView) => void;
}

function unitKey(unit: EuInformation): string {
  return `${unit.namespaceUri}|${unit.unitId}`;
}

function unitLabel(unit: EuInformation): string {
  return `${unit.displayName.text} — ${unit.description.text}`;
}

function matches(unit: EuInformation, query: string): boolean {
  const q = query.trim().toLowerCase();
  return (
    q === '' ||
    unit.displayName.text.toLowerCase().includes(q) ||
    unit.description.text.toLowerCase().includes(q)
  );
}

/** 範囲の入力欄の状態 */
interface RangeInput {
  enabled: boolean;
  low: string;
  high: string;
}

function rangeInput(range: Range | undefined): RangeInput {
  return range
    ? { enabled: true, low: String(range.low), high: String(range.high) }
    : { enabled: false, low: '', high: '' };
}

/** 入力を範囲にする。設定しないなら undefined、数でない・Low が High より大きいなら null */
function parseRange(input: RangeInput): Range | undefined | null {
  if (!input.enabled) {
    return undefined;
  }
  const low = input.low.trim() === '' ? NaN : Number(input.low);
  const high = input.high.trim() === '' ? NaN : Number(input.high);
  if (!Number.isFinite(low) || !Number.isFinite(high) || low > high) {
    return null;
  }
  return { low, high };
}

function sameRange(a: Range | undefined, b: Range | undefined): boolean {
  return a?.low === b?.low && a?.high === b?.high;
}

/** アナログ値の EngineeringUnits・EURange・InstrumentRange を編集する。内容が変わったら親が key で作り直す */
export function AnalogPropertiesForm({ view, units, onUpdate }: AnalogPropertiesFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [query, setQuery] = useState('');
  const [unit, setUnit] = useState(view.engineeringUnits ? unitKey(view.engineeringUnits) : '');
  const [euRange, setEuRange] = useState(() => rangeInput(view.euRange));
  const [instrumentRange, setInstrumentRange] = useState(() => rangeInput(view.instrumentRange));

  // 今の単位は一覧に無くても、検索に合わなくても選べるようにする
  const choices = useMemo(() => {
    const current = view.engineeringUnits;
    const listed = units.filter(
      (u) => matches(u, query) && (!current || unitKey(u) !== unitKey(current)),
    );
    return current ? [current, ...listed] : listed;
  }, [units, query, view.engineeringUnits]);

  const chosenUnit = choices.find((u) => unitKey(u) === unit);
  const eu = parseRange(euRange);
  const instrument = parseRange(instrumentRange);
  const valid = eu !== null && instrument !== null;
  const changed =
    unit !== (view.engineeringUnits ? unitKey(view.engineeringUnits) : '') ||
    !sameRange(eu ?? undefined, view.euRange) ||
    !sameRange(instrument ?? undefined, view.instrumentRange);

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (!valid || !changed) {
      return;
    }
    onUpdate({
      ...(chosenUnit && { engineeringUnits: chosenUnit }),
      ...(eu && { euRange: eu }),
      ...(instrument && { instrumentRange: instrument }),
    });
  };

  const rangeFields = (
    name: string,
    input: RangeInput,
    setInput: (input: RangeInput) => void,
  ) => (
    <fieldset aria-label={name}>
      <legend>{name}</legend>
      <label className="checkbox">
        <input
          type="checkbox"
          checked={input.enabled}
          onChange={(e) => setInput({ ...input, enabled: e.target.checked })}
        />
        {t.setRange(name)}
      </label>
      {(['low', 'high'] as const).map((bound) => (
        <label key={bound} className="range-bound">
          {bound === 'low' ? 'Low' : 'High'}
          <input
            inputMode="decimal"
            value={input[bound]}
            disabled={!input.enabled}
            onChange={(e) => setInput({ ...input, [bound]: e.target.value })}
          />
        </label>
      ))}
    </fieldset>
  );

  return (
    <form className="variable-attributes analog-properties" onSubmit={handleSubmit} aria-labelledby={`${id}-heading`}>
      <h3 id={`${id}-heading`}>{t.analogProperties}</h3>
      <label htmlFor={`${id}-search`}>{t.searchUnits}</label>
      <input
        id={`${id}-search`}
        type="search"
        value={query}
        onChange={(e) => setQuery(e.target.value)}
      />
      <label htmlFor={`${id}-unit`}>EngineeringUnits</label>
      <select id={`${id}-unit`} value={unit} onChange={(e) => setUnit(e.target.value)}>
        <option value="">{t.noUnit}</option>
        {choices.map((choice) => (
          <option key={unitKey(choice)} value={unitKey(choice)}>
            {unitLabel(choice)}
          </option>
        ))}
      </select>
      {rangeFields('EURange', euRange, setEuRange)}
      {rangeFields('InstrumentRange', instrumentRange, setInstrumentRange)}
      <button type="submit" disabled={!valid || !changed}>
        {t.apply}
      </button>
    </form>
  );
}
