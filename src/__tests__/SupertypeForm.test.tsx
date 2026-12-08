import { screen, fireEvent } from '@testing-library/react';
import { describe, it, expect, vi } from 'vitest';
import { renderInEnglish, renderInJapanese } from './i18n';
import { SupertypeForm, currentSupertype } from '../components/SupertypeForm';
import type { UANode } from '../types/nodeset';
import { types } from './typeFixtures';

const pumpType: UANode = {
  nodeClass: 'ObjectType',
  nodeId: 'ns=1;i=10',
  browseName: '1:PumpType',
  displayName: { text: 'PumpType' },
  isAbstract: false,
  references: [
    { referenceType: 'HasComponent', isForward: true, target: 'ns=1;i=11' },
    { referenceType: 'HasSubtype', isForward: false, target: 'i=58' },
  ],
};

const speed: UANode = {
  nodeClass: 'Variable',
  nodeId: 'ns=1;i=11',
  browseName: '1:Speed',
  displayName: { text: 'Speed' },
  references: [],
  dataType: 'Double',
  valueRank: -1,
  accessLevel: 1,
  userAccessLevel: 1,
  historizing: false,
};

function renderForm(node: UANode = pumpType) {
  const onChange = vi.fn();
  renderInEnglish(<SupertypeForm node={node} types={[...types, pumpType]} onChange={onChange} />);
  return onChange;
}

describe('currentSupertype', () => {
  it('reads the inverse HasSubtype reference, by name or by NodeId', () => {
    expect(currentSupertype(pumpType)).toBe('i=58');
    expect(
      currentSupertype({
        ...pumpType,
        references: [{ referenceType: 'i=45', isForward: false, target: 'ns=2;i=1' }],
      }),
    ).toBe('ns=2;i=1');
    expect(
      currentSupertype({
        ...pumpType,
        references: [{ referenceType: 'HasSubtype', isForward: true, target: 'ns=1;i=12' }],
      }),
    ).toBe('');
  });
});

describe('SupertypeForm', () => {
  it('shows the supertype of a type and offers the other types of the same class', () => {
    renderForm();
    expect(screen.getByRole('heading', { name: 'Supertype' })).toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: 'Supertype' })).toHaveValue('i=58');
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
    // 候補は入力した文字列で絞り込まれる
    fireEvent.change(screen.getByRole('combobox', { name: 'Supertype' }), {
      target: { value: 'ns=1' },
    });
    const candidates = [...document.querySelectorAll('datalist option')].map((option) =>
      option.getAttribute('value'),
    );
    expect(candidates).toEqual(
      types.filter((type) => type.nodeClass === 'ObjectType').map((type) => type.nodeId),
    );
  });

  it('changes the supertype to the trimmed NodeId', () => {
    const onChange = renderForm();
    fireEvent.change(screen.getByRole('combobox', { name: 'Supertype' }), { target: { value: ' ns=1;i=3001 ' } });
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
    expect(onChange).toHaveBeenCalledWith('ns=1;i=3001');
  });

  it('does not submit an empty or unchanged supertype', () => {
    const onChange = renderForm();
    fireEvent.change(screen.getByRole('combobox', { name: 'Supertype' }), { target: { value: ' ' } });
    fireEvent.submit(screen.getByRole('form', { name: 'Supertype' }));
    fireEvent.change(screen.getByRole('combobox', { name: 'Supertype' }), { target: { value: 'i=58' } });
    fireEvent.submit(screen.getByRole('form', { name: 'Supertype' }));
    expect(onChange).not.toHaveBeenCalled();
  });

  it('shows nothing for nodes that are not types', () => {
    renderForm(speed);
    expect(screen.queryByLabelText('Supertype')).toBeNull();
  });

  it('shows its labels in Japanese', () => {
    renderInJapanese(<SupertypeForm node={pumpType} types={types} onChange={vi.fn()} />);
    expect(screen.getByRole('heading', { name: '上位の型' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '適用' })).toBeDisabled();
  });
});
