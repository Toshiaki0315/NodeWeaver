import { screen, fireEvent, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { AddReferenceForm } from '../components/AddReferenceForm';
import { sampleOverview } from './fixtures';
import type { UANode } from '../types/nodeset';

const [device, temperature] = sampleOverview.nodes;

const drives: UANode = {
  nodeClass: 'ReferenceType',
  nodeId: 'ns=1;i=3000',
  browseName: '1:Drives',
  displayName: { text: 'Drives' },
  references: [],
  isAbstract: false,
  symmetric: false,
};

function renderForm(nodes: UANode[] = sampleOverview.nodes) {
  const onAdd = vi.fn();
  renderInEnglish(<AddReferenceForm node={temperature} nodes={nodes} onAdd={onAdd} />);
  return onAdd;
}

function change(label: string, value: string) {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

describe('AddReferenceForm', () => {
  it('starts with a forward HasComponent reference and no target', () => {
    renderForm();
    expect(screen.getByRole('heading', { name: 'Add reference' })).toBeInTheDocument();
    expect(screen.getByLabelText('ReferenceType')).toHaveValue('HasComponent');
    expect(screen.getByLabelText('Direction')).toHaveValue('forward');
    expect(screen.getByLabelText('Target')).toHaveValue('');
    expect(screen.getByRole('button', { name: 'Add reference' })).toBeDisabled();
  });

  it('adds a reference with the chosen type, direction and target', () => {
    const onAdd = renderForm();
    change('ReferenceType', 'Organizes');
    change('Direction', 'inverse');
    change('Target', '  ns=1;i=1001 ');
    fireEvent.click(screen.getByRole('button', { name: 'Add reference' }));

    expect(onAdd).toHaveBeenCalledWith({
      referenceType: 'Organizes',
      isForward: false,
      target: 'ns=1;i=1001',
    });
  });

  it('offers the reference types of events and alarms', () => {
    renderForm();
    const options = Array.from(
      (screen.getByLabelText('ReferenceType') as HTMLSelectElement).options,
    ).map((option) => option.value);
    expect(options).toEqual(
      expect.arrayContaining([
        'HasEventSource',
        'HasNotifier',
        'GeneratesEvent',
        'AlwaysGeneratesEvent',
        'HasCondition',
      ]),
    );
  });

  it('adds a HasInterface reference so that a type implements an Interface', () => {
    const onAdd = renderForm();
    change('ReferenceType', 'HasInterface');
    change('Target', 'ns=1;i=5000');
    fireEvent.click(screen.getByRole('button', { name: 'Add reference' }));
    expect(onAdd).toHaveBeenCalledWith({
      referenceType: 'HasInterface',
      isForward: true,
      target: 'ns=1;i=5000',
    });
  });

  it('does not add a reference without a target', () => {
    const onAdd = renderForm();
    change('Target', '   ');
    expect(screen.getByRole('button', { name: 'Add reference' })).toBeDisabled();
    fireEvent.submit(screen.getByRole('form', { name: 'Add reference' }));
    expect(onAdd).not.toHaveBeenCalled();
  });

  it('offers the reference types defined in the NodeSet', () => {
    const onAdd = renderForm([...sampleOverview.nodes, drives]);
    const select = screen.getByLabelText('ReferenceType');
    expect(within(select).getByRole('option', { name: 'Drives (ns=1;i=3000)' })).toHaveValue(
      'ns=1;i=3000',
    );
    change('ReferenceType', 'ns=1;i=3000');
    change('Target', 'ns=1;i=1001');
    fireEvent.click(screen.getByRole('button', { name: 'Add reference' }));
    expect(onAdd).toHaveBeenCalledWith(expect.objectContaining({ referenceType: 'ns=1;i=3000' }));
  });

  it('suggests the other nodes of the NodeSet as targets', () => {
    renderForm();
    const input = screen.getByLabelText('Target');
    const list = document.getElementById(input.getAttribute('list') ?? '');
    const options = Array.from(list?.querySelectorAll('option') ?? []).map((option) => [
      option.value,
      option.label,
    ]);
    expect(options).toEqual([
      [device.nodeId, 'SampleDevice'],
      ['ns=1;i=1003', 'Unit'],
      ['ns=1;i=2000', 'Reset'],
    ]);
  });

  it('shows its labels in Japanese', () => {
    renderInJapanese(
      <AddReferenceForm node={temperature} nodes={sampleOverview.nodes} onAdd={vi.fn()} />,
    );
    expect(screen.getByRole('heading', { name: '参照を追加' })).toBeInTheDocument();
    expect(screen.getByLabelText('ReferenceType')).toBeInTheDocument();
    expect(screen.getByLabelText('方向')).toBeInTheDocument();
    expect(screen.getByLabelText('参照先')).toBeInTheDocument();
    expect(screen.getByRole('option', { name: '逆方向' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '参照を追加' })).toBeDisabled();
  });
});
