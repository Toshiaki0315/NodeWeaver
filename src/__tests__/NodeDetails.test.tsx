import { fireEvent, screen, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { NodeDetails } from '../components/NodeDetails';
import { sampleOverview } from './fixtures';
import type { UANode } from '../types/nodeset';
import { deviceHealthEnumeration, deviceType } from './typeFixtures';

function field(label: string) {
  const term = screen.getByText(label, { selector: 'dt' });
  return term.nextElementSibling as HTMLElement;
}

describe('NodeDetails', () => {
  it('prompts for a selection when no node is selected', () => {
    renderInEnglish(<NodeDetails node={null} />);
    expect(screen.getByText('Select a node to see its attributes')).toBeInTheDocument();
  });

  it('shows the common attributes of the node', () => {
    renderInEnglish(<NodeDetails node={sampleOverview.nodes[1]} />);
    expect(screen.getByRole('heading', { name: 'Temperature' })).toBeInTheDocument();
    expect(field('NodeClass')).toHaveTextContent('Variable');
    expect(field('NodeId')).toHaveTextContent('ns=1;i=1002');
    expect(field('BrowseName')).toHaveTextContent('1:Temperature');
    expect(field('DisplayName')).toHaveTextContent('Temperature [en]');
    expect(field('Description')).toHaveTextContent('Current temperature');
  });

  it('shows the attributes and value of a variable', () => {
    renderInEnglish(
      <NodeDetails node={sampleOverview.nodes[1]} value={{ kind: 'scalar', text: '21.5' }} />,
    );
    expect(field('DataType')).toHaveTextContent('Double');
    expect(field('ValueRank')).toHaveTextContent('Scalar (-1)');
    expect(screen.queryByText('ArrayDimensions', { selector: 'dt' })).toBeNull();
    expect(field('AccessLevel')).toHaveTextContent('3 (CurrentRead, CurrentWrite)');
    expect(field('UserAccessLevel')).toHaveTextContent('1 (CurrentRead)');
    expect(field('Historizing')).toHaveTextContent('false');
    expect(field('Value')).toHaveTextContent(/^21\.5$/);
  });

  it('shows the raw XML of values that are not built-in scalars', () => {
    const node = {
      ...sampleOverview.nodes[1],
      valueRank: 1,
      arrayDimensions: '2',
      accessLevel: 0,
      value: '<ListOfInt32><Int32>1</Int32></ListOfInt32>',
    } as UANode;
    renderInEnglish(<NodeDetails node={node} value={null} />);
    expect(field('ValueRank')).toHaveTextContent('OneDimension (1)');
    expect(field('ArrayDimensions')).toHaveTextContent('2');
    expect(field('AccessLevel')).toHaveTextContent(/^0$/);
    expect(field('Value')).toHaveTextContent('<ListOfInt32><Int32>1</Int32></ListOfInt32>');
  });

  it('shows arrays and structures in a short form', () => {
    const node = {
      ...sampleOverview.nodes[1],
      valueRank: 1,
      value: '<ListOfInt32><Int32>1</Int32><Int32>2</Int32></ListOfInt32>',
    } as UANode;
    const { unmount } = renderInEnglish(
      <NodeDetails node={node} value={{ kind: 'array', typeName: 'Int32', items: ['1', '2'] }} />,
    );
    expect(field('Value')).toHaveTextContent(/^\[1, 2\]$/);
    unmount();
    renderInEnglish(
      <NodeDetails
        node={{ ...node, valueRank: -1, value: '<ExtensionObject/>' } as UANode}
        value={{
          kind: 'structure',
          fields: [
            { name: 'Target', typeName: 'Double', isArray: false },
            { name: 'Steps', typeName: 'Int32', isArray: true },
          ],
          values: [
            { name: 'Target', text: '21.5' },
            { name: 'Steps', items: ['1'] },
          ],
        }}
      />,
    );
    expect(field('Value')).toHaveTextContent(/^Target=21\.5, Steps=\[1\]$/);
  });

  it('shows the attributes of a variable type', () => {
    const node: UANode = {
      nodeClass: 'VariableType',
      nodeId: 'ns=1;i=5',
      browseName: '1:SpeedType',
      displayName: { text: 'SpeedType' },
      references: [],
      dataType: 'Double',
      valueRank: 7,
      isAbstract: true,
    };
    renderInEnglish(<NodeDetails node={node} />);
    expect(field('DataType')).toHaveTextContent('Double');
    expect(field('ValueRank')).toHaveTextContent(/^7$/);
    expect(field('IsAbstract')).toHaveTextContent('true');
    expect(screen.queryByText('Value', { selector: 'dt' })).toBeNull();
    expect(screen.queryByText('AccessLevel', { selector: 'dt' })).toBeNull();
  });

  it('omits the description and locale when absent', () => {
    renderInEnglish(<NodeDetails node={sampleOverview.nodes[0]} />);
    expect(field('DisplayName')).toHaveTextContent(/^SampleDevice$/);
    expect(screen.queryByText('Description', { selector: 'dt' })).toBeNull();
  });

  it('lists references with direction and target', () => {
    renderInEnglish(<NodeDetails node={sampleOverview.nodes[0]} />);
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

  it('removes a reference with its button', () => {
    const onDeleteReference = vi.fn();
    renderInEnglish(
      <NodeDetails node={sampleOverview.nodes[0]} onDeleteReference={onDeleteReference} />,
    );
    fireEvent.click(
      screen.getByRole('button', { name: 'Remove the HasTypeDefinition reference to i=58' }),
    );
    expect(onDeleteReference).toHaveBeenCalledWith({
      referenceType: 'HasTypeDefinition',
      isForward: true,
      target: 'i=58',
    });
  });

  it('has no remove buttons when references cannot be removed', () => {
    renderInEnglish(<NodeDetails node={sampleOverview.nodes[0]} />);
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('shows a placeholder when the node has no references', () => {
    renderInEnglish(<NodeDetails node={sampleOverview.nodes[3]} />);
    expect(screen.getByText('No references')).toBeInTheDocument();
    expect(screen.queryByRole('table')).toBeNull();
  });

  it('shows its labels in Japanese and keeps OPC UA attribute names', () => {
    renderInJapanese(<NodeDetails node={sampleOverview.nodes[1]} />);
    expect(screen.getByText('BrowseName')).toBeInTheDocument();
    const table = screen.getByRole('table', { name: '参照' });
    expect(within(table).getByRole('columnheader', { name: '方向' })).toBeInTheDocument();
    expect(within(table).getByRole('columnheader', { name: '参照先' })).toBeInTheDocument();
    expect(within(table).getAllByText('逆方向').length).toBeGreaterThan(0);
  });

  it('labels the remove buttons in Japanese', () => {
    renderInJapanese(<NodeDetails node={sampleOverview.nodes[1]} onDeleteReference={vi.fn()} />);
    const button = screen.getByRole('button', {
      name: 'ns=1;i=1001 への HasComponent 参照を削除',
    });
    expect(button).toHaveTextContent('削除');
  });

  it('prompts for a selection in Japanese', () => {
    renderInJapanese(<NodeDetails node={null} />);
    expect(screen.getByText('ノードを選択すると属性が表示されます')).toBeInTheDocument();
  });

  it('names reference targets and DataTypes that are known nodes', () => {
    const node = {
      ...sampleOverview.nodes[1],
      dataType: 'ns=2;i=6244',
      references: [
        { referenceType: 'HasInterface', isForward: true, target: 'ns=2;i=1002' },
        { referenceType: 'HasTypeDefinition', isForward: true, target: 'i=63' },
      ],
    } as UANode;
    renderInEnglish(<NodeDetails node={node} knownNodes={[deviceType, deviceHealthEnumeration]} />);
    expect(field('DataType')).toHaveTextContent('DeviceHealthEnumeration (ns=2;i=6244)');
    const table = screen.getByRole('table', { name: 'References' });
    expect(
      within(table).getByRole('cell', { name: 'DeviceType (ns=2;i=1002)' }),
    ).toBeInTheDocument();
    expect(within(table).getByRole('cell', { name: 'i=63' })).toBeInTheDocument();
  });
});
