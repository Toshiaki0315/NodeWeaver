import { render, screen, within } from '@testing-library/react';
import { describe, it, expect } from 'vitest';
import { NodeDetails } from '../components/NodeDetails';
import { sampleOverview } from './fixtures';

function field(label: string) {
  const term = screen.getByText(label, { selector: 'dt' });
  return term.nextElementSibling as HTMLElement;
}

describe('NodeDetails', () => {
  it('prompts for a selection when no node is selected', () => {
    render(<NodeDetails node={null} />);
    expect(screen.getByText('Select a node to see its attributes')).toBeInTheDocument();
  });

  it('shows the common attributes of the node', () => {
    render(<NodeDetails node={sampleOverview.nodes[1]} />);
    expect(screen.getByRole('heading', { name: 'Temperature' })).toBeInTheDocument();
    expect(field('NodeClass')).toHaveTextContent('Variable');
    expect(field('NodeId')).toHaveTextContent('ns=1;i=1002');
    expect(field('BrowseName')).toHaveTextContent('1:Temperature');
    expect(field('DisplayName')).toHaveTextContent('Temperature [en]');
    expect(field('Description')).toHaveTextContent('Current temperature');
  });

  it('omits the description and locale when absent', () => {
    render(<NodeDetails node={sampleOverview.nodes[0]} />);
    expect(field('DisplayName')).toHaveTextContent(/^SampleDevice$/);
    expect(screen.queryByText('Description', { selector: 'dt' })).toBeNull();
  });

  it('lists references with direction and target', () => {
    render(<NodeDetails node={sampleOverview.nodes[0]} />);
    const table = screen.getByRole('table', { name: 'References' });
    const rows = within(table).getAllByRole('row').slice(1);
    expect(rows).toHaveLength(2);
    expect(rows[0]).toHaveTextContent('Organizes');
    expect(rows[0]).toHaveTextContent('Inverse');
    expect(rows[0]).toHaveTextContent('i=85');
    expect(rows[1]).toHaveTextContent('HasTypeDefinition');
    expect(rows[1]).toHaveTextContent('Forward');
    expect(rows[1]).toHaveTextContent('i=58');
  });

  it('shows a placeholder when the node has no references', () => {
    render(<NodeDetails node={sampleOverview.nodes[3]} />);
    expect(screen.getByText('No references')).toBeInTheDocument();
    expect(screen.queryByRole('table')).toBeNull();
  });
});
