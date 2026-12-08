import { useId, useState, type FormEvent } from 'react';
import type { StateMachineView } from '../types/nodeset';
import { hasQualifiedName } from './format';
import { useI18n } from '../i18n/I18nProvider';

export interface NewState {
  browseName: string;
  /** 省くと空いている次の番号 */
  number?: number;
  /** 最初の状態（InitialStateType）か */
  initial: boolean;
}

export interface NewTransition {
  browseName: string;
  number?: number;
  /** 遷移元・遷移先の State の NodeId */
  from: string;
  to: string;
}

interface StateMachineFormProps {
  machine: StateMachineView;
  /** 新しい BrowseName の名前空間の接頭辞（例: "1:"） */
  namespacePrefix: string;
  onAddState: (state: NewState) => void;
  onAddTransition: (transition: NewTransition) => void;
  /** State・Transition のノードを選ぶ */
  onSelect: (nodeId: string) => void;
}

/** 番号の欄の値（空なら省略、0 以上の整数でなければ null） */
function optionalNumber(text: string): number | undefined | null {
  const trimmed = text.trim();
  if (trimmed === '') {
    return undefined;
  }
  return /^\d+$/.test(trimmed) ? Number(trimmed) : null;
}

/**
 * ステートマシンの型の State と Transition の一覧と追加。
 * ノードや内容が変わったら親が key で作り直す
 */
export function StateMachineForm({
  machine,
  namespacePrefix,
  onAddState,
  onAddTransition,
  onSelect,
}: StateMachineFormProps) {
  const id = useId();
  const { t } = useI18n();
  const { states, transitions } = machine;

  const [stateName, setStateName] = useState(namespacePrefix);
  const [stateNumber, setStateNumber] = useState('');
  const [initial, setInitial] = useState(false);
  const [transitionName, setTransitionName] = useState(namespacePrefix);
  const [transitionNumber, setTransitionNumber] = useState('');
  const [from, setFrom] = useState(states[0]?.nodeId ?? '');
  const [to, setTo] = useState(states[0]?.nodeId ?? '');

  const parsedStateNumber = optionalNumber(stateNumber);
  const canAddState = hasQualifiedName(stateName) && parsedStateNumber !== null;
  const parsedTransitionNumber = optionalNumber(transitionNumber);
  const canAddTransition = hasQualifiedName(transitionName) && parsedTransitionNumber !== null;

  const stateLabel = (nodeId?: string) =>
    nodeId === undefined
      ? '—'
      : (states.find((state) => state.nodeId === nodeId)?.browseName ?? nodeId);

  const handleAddState = (event: FormEvent) => {
    event.preventDefault();
    if (!canAddState) {
      return;
    }
    onAddState({
      browseName: stateName.trim(),
      ...(parsedStateNumber !== undefined && { number: parsedStateNumber }),
      initial,
    });
  };

  const handleAddTransition = (event: FormEvent) => {
    event.preventDefault();
    if (!canAddTransition) {
      return;
    }
    onAddTransition({
      browseName: transitionName.trim(),
      ...(parsedTransitionNumber !== undefined && { number: parsedTransitionNumber }),
      from,
      to,
    });
  };

  const selectButton = (nodeId: string, browseName: string) => (
    <button
      type="button"
      className="link-button"
      title={nodeId}
      aria-label={t.select(browseName)}
      onClick={() => onSelect(nodeId)}
    >
      {browseName}
    </button>
  );

  const stateOptions = states.map((state) => (
    <option key={state.nodeId} value={state.nodeId}>
      {state.browseName}
    </option>
  ));

  return (
    <section className="state-machine">
      <h3>{t.stateMachine}</h3>
      {states.length === 0 ? (
        <p className="placeholder">{t.noStates}</p>
      ) : (
        <table aria-label={t.states}>
          <thead>
            <tr>
              <th>{t.states}</th>
              <th>{t.elementNumber}</th>
              <th>
                <span className="visually-hidden">{t.initialState}</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {states.map((state) => (
              <tr key={state.nodeId}>
                <td>{selectButton(state.nodeId, state.browseName)}</td>
                <td>{state.number ?? '—'}</td>
                <td>{state.initial && t.initialMark}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {transitions.length > 0 && (
        <table aria-label={t.transitions}>
          <thead>
            <tr>
              <th>{t.transitions}</th>
              <th>{t.elementNumber}</th>
              <th>{t.fromState}</th>
              <th>{t.toState}</th>
            </tr>
          </thead>
          <tbody>
            {transitions.map((transition) => (
              <tr key={transition.nodeId}>
                <td>{selectButton(transition.nodeId, transition.browseName)}</td>
                <td>{transition.number ?? '—'}</td>
                <td>{stateLabel(transition.from)}</td>
                <td>{stateLabel(transition.to)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      <form
        className="variable-attributes"
        onSubmit={handleAddState}
        aria-labelledby={`${id}-add-state`}
      >
        <h4 id={`${id}-add-state`}>{t.addState}</h4>
        <label htmlFor={`${id}-state-name`}>BrowseName</label>
        <input
          id={`${id}-state-name`}
          value={stateName}
          onChange={(e) => setStateName(e.target.value)}
        />
        <label htmlFor={`${id}-state-number`}>{t.elementNumber}</label>
        <input
          id={`${id}-state-number`}
          value={stateNumber}
          placeholder={t.nextNumber}
          onChange={(e) => setStateNumber(e.target.value)}
        />
        <label htmlFor={`${id}-initial`}>{t.initialState}</label>
        <input
          id={`${id}-initial`}
          type="checkbox"
          checked={initial}
          onChange={(e) => setInitial(e.target.checked)}
        />
        <button type="submit" disabled={!canAddState}>
          {t.addState}
        </button>
      </form>

      {states.length > 0 && (
        <form
          className="variable-attributes"
          onSubmit={handleAddTransition}
          aria-labelledby={`${id}-add-transition`}
        >
          <h4 id={`${id}-add-transition`}>{t.addTransition}</h4>
          <label htmlFor={`${id}-transition-name`}>BrowseName</label>
          <input
            id={`${id}-transition-name`}
            value={transitionName}
            onChange={(e) => setTransitionName(e.target.value)}
          />
          <label htmlFor={`${id}-transition-number`}>{t.elementNumber}</label>
          <input
            id={`${id}-transition-number`}
            value={transitionNumber}
            placeholder={t.nextNumber}
            onChange={(e) => setTransitionNumber(e.target.value)}
          />
          <label htmlFor={`${id}-from`}>{t.fromState}</label>
          <select id={`${id}-from`} value={from} onChange={(e) => setFrom(e.target.value)}>
            {stateOptions}
          </select>
          <label htmlFor={`${id}-to`}>{t.toState}</label>
          <select id={`${id}-to`} value={to} onChange={(e) => setTo(e.target.value)}>
            {stateOptions}
          </select>
          <button type="submit" disabled={!canAddTransition}>
            {t.addTransition}
          </button>
        </form>
      )}
    </section>
  );
}
