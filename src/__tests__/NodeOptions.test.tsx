import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { MAX_NODE_OPTIONS, NodeOptions } from '../components/NodeOptions';
import { AddReferenceForm } from '../components/AddReferenceForm';
import { renderInEnglish } from './i18n';
import { sampleOverview } from './fixtures';
import type { UANode, VariableNode } from '../types/nodeset';

const candidates: UANode[] = Array.from({ length: 500 }, (_, i) => ({
  nodeClass: 'Object',
  nodeId: `ns=1;i=${i + 1}`,
  browseName: `1:Pump${i + 1}`,
  displayName: { text: `Pump${i + 1}` },
  references: [],
  eventNotifier: 0,
}));

function options(): [string, string][] {
  return Array.from(document.querySelectorAll('#nodes option')).map((option) => [
    (option as HTMLOptionElement).value,
    (option as HTMLOptionElement).label,
  ]);
}

describe('NodeOptions', () => {
  it('offers only the first candidates while nothing is typed', () => {
    render(<NodeOptions id="nodes" candidates={candidates} query="" />);
    expect(options()).toHaveLength(MAX_NODE_OPTIONS);
    expect(options()[0]).toEqual(['ns=1;i=1', 'Pump1']);
  });

  it('offers candidates whose name or NodeId contains the typed text', () => {
    const { rerender } = render(
      <NodeOptions id="nodes" candidates={candidates} query=" PUMP49">
        <option value="i=85" label="Objects" />
      </NodeOptions>,
    );
    expect(options()).toEqual([
      ['i=85', 'Objects'],
      ['ns=1;i=49', 'Pump49'],
      ...Array.from({ length: 10 }, (_, i): [string, string] => [
        `ns=1;i=${490 + i}`,
        `Pump${490 + i}`,
      ]),
    ]);
    rerender(<NodeOptions id="nodes" candidates={candidates} query="i=250" />);
    expect(options()).toEqual([['ns=1;i=250', 'Pump250']]);
  });

  it('narrows the targets of a new reference as they are typed', () => {
    const temperature = sampleOverview.nodes[1] as VariableNode;
    renderInEnglish(
      <AddReferenceForm node={temperature} nodes={sampleOverview.nodes} onAdd={vi.fn()} />,
    );
    const input = screen.getByLabelText('Target');
    fireEvent.change(input, { target: { value: 'uni' } });
    const list = document.getElementById(input.getAttribute('list') ?? '');
    expect(Array.from(list?.querySelectorAll('option') ?? []).map((o) => o.label)).toEqual([
      'Unit',
    ]);
  });
});
