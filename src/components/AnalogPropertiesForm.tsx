import { useId, useMemo, useState, type FormEvent } from 'react';
import type {
  AnalogProperty,
  AnalogUpdate,
  AnalogView,
  EuInformation,
  Range,
} from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';

interface AnalogPropertiesFormProps {
  view: AnalogView;
  /** 選べる単位（UNECE） */
  units: EuInformation[];
  onUpdate: (update: AnalogUpdate) => void;
}

/** 読めない単位のプロパティを今のまま残す選択肢の値 */
const KEEP_UNIT = 'keep';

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

/** `unreadable` は、プロパティはあるが値が無いか読めないかどうか。そのときは空欄のまま有効にする */
function rangeInput(range: Range | undefined, unreadable: boolean): RangeInput {
  return range
    ? { enabled: true, low: String(range.low), high: String(range.high) }
    : { enabled: unreadable, low: '', high: '' };
}

/**
 * 入力を範囲にする。設定しないなら undefined、数でない・Low が High より大きいなら null、
 * 値の読めないプロパティの欄が空のままなら 'keep'
 */
function parseRange(input: RangeInput, unreadable: boolean): Range | undefined | null | 'keep' {
  if (!input.enabled) {
    return undefined;
  }
  if (unreadable && input.low.trim() === '' && input.high.trim() === '') {
    return 'keep';
  }
  const low = input.low.trim() === '' ? NaN : Number(input.low);
  const high = input.high.trim() === '' ? NaN : Number(input.high);
  if (!Number.isFinite(low) || !Number.isFinite(high) || low > high) {
    return null;
  }
  return { low, high };
}

/** 範囲の入力が今のプロパティから変わったか */
function rangeChanged(
  parsed: ReturnType<typeof parseRange>,
  current: Range | undefined,
  unreadable: boolean,
): boolean {
  if (parsed === 'keep') {
    return false;
  }
  return unreadable || parsed?.low !== current?.low || parsed?.high !== current?.high;
}

/** アナログ値の EngineeringUnits・EURange・InstrumentRange を編集する。内容が変わったら親が key で作り直す */
export function AnalogPropertiesForm({ view, units, onUpdate }: AnalogPropertiesFormProps) {
  const id = useId();
  const { t } = useI18n();
  const [query, setQuery] = useState('');
  const isUnreadable = (property: AnalogProperty) => view.unreadable?.includes(property) ?? false;
  const unitUnreadable = isUnreadable('engineeringUnits');
  const euUnreadable = isUnreadable('euRange');
  const instrumentUnreadable = isUnreadable('instrumentRange');

  const currentUnit = view.engineeringUnits
    ? unitKey(view.engineeringUnits)
    : unitUnreadable
      ? KEEP_UNIT
      : '';
  const [unit, setUnit] = useState(currentUnit);
  const [euRange, setEuRange] = useState(() => rangeInput(view.euRange, euUnreadable));
  const [instrumentRange, setInstrumentRange] = useState(() =>
    rangeInput(view.instrumentRange, instrumentUnreadable),
  );

  // 今の単位は一覧に無くても、今の単位と選んだ単位は検索に合わなくても選べるようにする
  const choices = useMemo(() => {
    const current = view.engineeringUnits;
    const listed = units.filter(
      (u) =>
        (matches(u, query) || unitKey(u) === unit) &&
        (!current || unitKey(u) !== unitKey(current)),
    );
    return current ? [current, ...listed] : listed;
  }, [units, query, unit, view.engineeringUnits]);

  const chosenUnit = choices.find((u) => unitKey(u) === unit);
  const eu = parseRange(euRange, euUnreadable);
  const instrument = parseRange(instrumentRange, instrumentUnreadable);
  const valid = eu !== null && instrument !== null;
  const changed =
    unit !== currentUnit ||
    (valid &&
      (rangeChanged(eu, view.euRange, euUnreadable) ||
        rangeChanged(instrument, view.instrumentRange, instrumentUnreadable)));

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (!valid || !changed) {
      return;
    }
    const keep: AnalogProperty[] = [
      ...(unit === KEEP_UNIT ? (['engineeringUnits'] as const) : []),
      ...(eu === 'keep' ? (['euRange'] as const) : []),
      ...(instrument === 'keep' ? (['instrumentRange'] as const) : []),
    ];
    onUpdate({
      ...(chosenUnit && { engineeringUnits: chosenUnit }),
      ...(eu && eu !== 'keep' && { euRange: eu }),
      ...(instrument && instrument !== 'keep' && { instrumentRange: instrument }),
      ...(keep.length > 0 && { keep }),
    });
  };

  const rangeFields = (
    name: string,
    input: RangeInput,
    setInput: (input: RangeInput) => void,
    unreadable: boolean,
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
      {unreadable && <p className="hint">{t.unreadableProperty}</p>}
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
        {unitUnreadable && <option value={KEEP_UNIT}>{t.keepUnit}</option>}
        <option value="">{t.noUnit}</option>
        {choices.map((choice) => (
          <option key={unitKey(choice)} value={unitKey(choice)}>
            {unitLabel(choice)}
          </option>
        ))}
      </select>
      {unitUnreadable && <p className="hint">{t.unreadableProperty}</p>}
      {rangeFields('EURange', euRange, setEuRange, euUnreadable)}
      {rangeFields('InstrumentRange', instrumentRange, setInstrumentRange, instrumentUnreadable)}
      <button type="submit" disabled={!valid || !changed}>
        {t.apply}
      </button>
    </form>
  );
}
