import { fireEvent, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { EdgeProps, NodeProps } from '@xyflow/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { NetworkNodeView } from '../network/NetworkNodeView';
import { NetworkEdgeView } from '../network/NetworkEdgeView';
import { NetworkSearchBox } from '../network/NetworkSearchBox';
import { NetworkPropertyPanel } from '../network/NetworkPropertyPanel';
import { NetworkLegend } from '../network/NetworkLegend';
import type { NetworkFlowNode, NetworkNodeData } from '../network/elements';
import { referenceTypeJa } from '../network/translate';
import {
  BASE_OBJECT_TYPE,
  graph,
  OBJECTS,
  PUMP,
  pumpGraph,
  ROOT,
  SPEED,
} from './networkFixtures';

vi.mock('@xyflow/react', async (importOriginal) =>
  (await import('./flowStub')).flowStub(await importOriginal<typeof import('@xyflow/react')>()),
);

const nodeData: NetworkNodeData = {
  label: 'Objects\n(オブジェクト)',
  nodeClass: 'Object',
  own: false,
  hidden: 3,
  dimmed: false,
  selected: false,
};
const nodeView = (data: Partial<NetworkNodeData> = {}) => (
  <NetworkNodeView {...({ id: 'n', data: { ...nodeData, ...data } } as NodeProps<NetworkFlowNode>)} />
);

describe('NetworkNodeView', () => {
  it('draws the name in the shape of the NodeClass with the number of hidden children', () => {
    const { container } = renderInEnglish(nodeView());
    const node = container.querySelector('.network-node')!;
    expect(node).toHaveClass('network-shape-ellipse', 'network-reference');
    expect(node).not.toHaveClass('network-dimmed', 'network-selected', 'network-own');
    expect(node).toHaveAttribute('title', 'Objects (オブジェクト)');
    expect(node.querySelector('.network-node-label')!.textContent).toBe('Objects\n(オブジェクト)');
    expect(node.querySelector('.network-node-shape')).toHaveStyle({ backgroundColor: '#3b82f6' });
    expect(screen.getByTitle('3 hidden children')).toHaveTextContent('＋3');
    expect(screen.getByTestId('handle-source')).toBeInTheDocument();
    expect(screen.getByTestId('handle-target')).toBeInTheDocument();
  });

  it('marks own, dimmed and selected nodes, and has no badge without hidden children', () => {
    const { container } = renderInJapanese(
      nodeView({ nodeClass: 'Method', own: true, dimmed: true, selected: true, hidden: 0 }),
    );
    expect(container.querySelector('.network-node')).toHaveClass(
      'network-shape-diamond',
      'network-own',
      'network-dimmed',
      'network-selected',
    );
    expect(container.querySelector('.network-node-badge')).toBeNull();
  });
});

describe('NetworkEdgeView', () => {
  it('draws a straight line between the edges of the two nodes', () => {
    renderInEnglish(
      <NetworkEdgeView
        {...({
          id: 'e',
          sourceX: 0,
          sourceY: 0,
          targetX: 300,
          targetY: 0,
          label: 'HasComponent',
        } as EdgeProps)}
      />,
    );
    expect(screen.getByTestId('edge-path')).toHaveAttribute('d', 'M 86,0 L 214,0');
    expect(screen.getByText('HasComponent')).toBeInTheDocument();
  });
});

describe('NetworkSearchBox', () => {
  const type = (value: string) =>
    fireEvent.change(screen.getByRole('searchbox'), { target: { value } });

  it('lists the nodes that match two or more letters and shows the chosen one', () => {
    const onChoose = vi.fn();
    renderInEnglish(<NetworkSearchBox graph={pumpGraph} onChoose={onChoose} />);
    expect(screen.getByRole('searchbox', { name: 'Find nodes' })).toHaveAttribute(
      'placeholder',
      'Find nodes (2 or more letters)',
    );
    type('p');
    expect(screen.queryByRole('listbox')).toBeNull();
    type(' PU ');
    expect(screen.getAllByRole('option').map((option) => option.textContent)).toEqual([
      'ObjectPump',
    ]);
    fireEvent.mouseDown(screen.getByRole('option'));
    expect(onChoose).toHaveBeenCalledWith(PUMP);
    expect(screen.queryByRole('listbox')).toBeNull();
  });

  it('finds nodes by BrowseName and NodeId, and says when nothing matches', () => {
    renderInEnglish(<NetworkSearchBox graph={pumpGraph} onChoose={vi.fn()} />);
    type('speedrpm');
    expect(screen.getByRole('option')).toHaveTextContent('Speed');
    type('i=1002');
    expect(screen.getByRole('option')).toHaveTextContent('Speed');
    type('i=100');
    expect(screen.getAllByRole('option')).toHaveLength(2);
    // 名前空間 URI は探さない
    type('example.com');
    expect(screen.getByText('No nodes found')).toBeInTheDocument();
    type('オブジェ');
    expect(screen.getByText('No nodes found')).toBeInTheDocument();
  });

  it('finds standard nodes by their Japanese name in Japanese', () => {
    renderInJapanese(<NetworkSearchBox graph={pumpGraph} onChoose={vi.fn()} />);
    type('ルー');
    expect(screen.getByRole('option')).toHaveTextContent('Root（ルート）');
    type('zz');
    expect(screen.getByText('該当するノードはありません')).toBeInTheDocument();
  });

  it('ignores Enter and Escape that end an IME conversion', () => {
    const onChoose = vi.fn();
    renderInJapanese(<NetworkSearchBox graph={pumpGraph} onChoose={onChoose} />);
    type('ルー');
    const input = screen.getByRole('searchbox');
    fireEvent.keyDown(input, { key: 'Enter', isComposing: true });
    fireEvent.keyDown(input, { key: 'Enter', keyCode: 229 });
    fireEvent.keyDown(input, { key: 'Escape', keyCode: 229 });
    expect(onChoose).not.toHaveBeenCalled();
    expect(screen.getByRole('option')).toHaveTextContent('Root（ルート）');
  });

  it('chooses the first match with Enter and closes with Escape or when focus leaves', () => {
    const onChoose = vi.fn();
    renderInEnglish(<NetworkSearchBox graph={pumpGraph} onChoose={onChoose} />);
    const input = screen.getByRole('searchbox');
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(onChoose).not.toHaveBeenCalled();
    type('ty');
    fireEvent.keyDown(input, { key: 'Escape' });
    expect(screen.queryByRole('listbox')).toBeNull();
    fireEvent.focus(input);
    expect(screen.getAllByRole('option')).toHaveLength(2);
    fireEvent.blur(input);
    expect(screen.queryByRole('listbox')).toBeNull();
    fireEvent.focus(input);
    fireEvent.keyDown(input, { key: 'a' });
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(onChoose).toHaveBeenCalledTimes(1);
    expect(onChoose.mock.calls[0][0]).toContain('i=86');
  });

  it('lists at most 20 matches', () => {
    const many = graph(
      Array.from({ length: 30 }, (_, i) => `Node${i}`),
      [],
    );
    renderInEnglish(<NetworkSearchBox graph={many} onChoose={vi.fn()} />);
    type('node');
    expect(screen.getAllByRole('option')).toHaveLength(20);
  });
});

describe('NetworkPropertyPanel', () => {
  it('asks to choose a node when none is selected', () => {
    renderInEnglish(<NetworkPropertyPanel graph={pumpGraph} selectedId={null} onShow={vi.fn()} />);
    expect(screen.getByRole('heading', { name: 'Properties' })).toBeInTheDocument();
    expect(screen.getByText('Click a node to see its details')).toBeInTheDocument();
  });

  it('shows the attributes and the references of the selected node', () => {
    const onShow = vi.fn();
    renderInEnglish(<NetworkPropertyPanel graph={pumpGraph} selectedId={PUMP} onShow={onShow} />);
    const panel = screen.getByRole('complementary', { name: 'Properties' });
    expect(within(panel).getByRole('heading', { name: 'Pump' })).toBeInTheDocument();
    const rows = within(panel)
      .getAllByRole('row')
      .map((row) => row.textContent);
    expect(rows).toEqual([
      'NodeIdns=1;i=1001',
      'Namespacehttp://example.com/Pump/',
      'BrowseNamePump',
      'DisplayNamePump',
      'NodeClassObject',
      'Defined inThis NodeSet',
    ]);
    expect(within(panel).queryByText('Description')).toBeNull();
    const references = within(panel)
      .getAllByRole('listitem')
      .map((item) => item.textContent);
    expect(references).toEqual([
      'Organizes← Objects',
      'HasComponent→ Speed',
      'HasTypeDefinition→ BaseObjectType',
    ]);
    fireEvent.click(within(panel).getByRole('button', { name: 'Show Speed' }));
    expect(onShow).toHaveBeenCalledWith(SPEED);
  });

  it('shows the description, and the identifier when the namespace is not in the NodeSet', () => {
    const lone = { ...pumpGraph.nodes[0], nodeId: undefined };
    renderInEnglish(
      <NetworkPropertyPanel
        graph={{ ...pumpGraph, nodes: [lone], edges: [] }}
        selectedId={ROOT}
        onShow={vi.fn()}
      />,
    );
    expect(screen.getByRole('row', { name: /NodeId/ })).toHaveTextContent('NodeIdi=84');
    expect(screen.getByRole('row', { name: /Defined in/ })).toHaveTextContent('Reference NodeSet');
    expect(screen.getByText('The root of the address space.')).toBeInTheDocument();
    expect(screen.getByRole('listitem')).toHaveTextContent('None');
  });

  it('adds the Japanese names and descriptions in Japanese', () => {
    renderInJapanese(
      <NetworkPropertyPanel graph={pumpGraph} selectedId={OBJECTS} onShow={vi.fn()} />,
    );
    const panel = screen.getByRole('complementary', { name: 'プロパティ' });
    expect(panel).toHaveTextContent('オブジェクト');
    expect(within(panel).getByRole('row', { name: /NodeClass/ })).toHaveTextContent(
      'Object オブジェクト（インスタンス）',
    );
    expect(panel).toHaveTextContent('サーバーのアドレス空間でオブジェクトを探す際の起点となるフォルダ。');
    expect(within(panel).getAllByRole('listitem')[0]).toHaveTextContent(
      `Organizes（${referenceTypeJa('Organizes')}）← Root`,
    );
    expect(within(panel).getByRole('button', { name: 'Pump を表示' })).toBeInTheDocument();
  });

  it('shows nothing for a selected node that is no longer in the graph', () => {
    renderInEnglish(
      <NetworkPropertyPanel graph={pumpGraph} selectedId="gone" onShow={vi.fn()} />,
    );
    expect(screen.getByText('Click a node to see its details')).toBeInTheDocument();
    expect(screen.queryByText(BASE_OBJECT_TYPE)).toBeNull();
  });
});

describe('NetworkLegend', () => {
  it('explains the shapes and the lines', () => {
    renderInEnglish(<NetworkLegend />);
    const legend = screen.getByRole('group', { name: 'Legend' });
    expect(within(legend).getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      'Object',
      'Variable',
      'Method',
      'ObjectType',
      'VariableType',
      'ReferenceType',
      'DataType',
      'HasComponent',
      'HasProperty',
      'Organizes',
      'HasTypeDefinition',
      'HasSubtype',
      'Others',
    ]);
    expect(legend).toHaveTextContent('Click a node marked ＋n to show or hide its children');
    // 図に重なるので、畳める
    expect(legend.tagName).toBe('DETAILS');
    expect(legend).toHaveAttribute('open');
    expect(within(legend).getByText('Legend').tagName).toBe('SUMMARY');
  });

  it('adds the Japanese names in Japanese', () => {
    renderInJapanese(<NetworkLegend />);
    const legend = screen.getByRole('group', { name: '凡例' });
    expect(legend).toHaveTextContent('Variable（変数）');
    expect(legend).toHaveTextContent(`HasComponent（${referenceTypeJa('HasComponent')}）`);
    expect(legend).toHaveTextContent('その他');
  });
});
