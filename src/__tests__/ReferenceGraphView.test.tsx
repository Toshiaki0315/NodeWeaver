import { screen, fireEvent } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import type { ReactNode } from 'react';
import type { Edge, Node } from '@xyflow/react';
import { ReferenceGraphView } from '../components/ReferenceGraphView';
import { sampleGraph } from './fixtures';

interface FlowStubProps {
  nodes: Node<{ label: string }>[];
  edges: Edge[];
  onNodeClick: (event: unknown, node: Node) => void;
  children: ReactNode;
  fitView?: boolean;
}

// jsdom では React Flow の描画（サイズ計測・SVG）が動かないため、受け渡しだけを検証する
vi.mock('@xyflow/react', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@xyflow/react')>()),
  ReactFlow: ({ nodes, edges, onNodeClick, children, fitView }: FlowStubProps) => (
    <div data-testid="flow" data-fit-view={String(fitView)}>
      {nodes.map((node) => (
        <button key={node.id} type="button" onClick={(event) => onNodeClick(event, node)}>
          {node.data.label}
        </button>
      ))}
      {edges.map((edge) => (
        <span key={edge.id}>{`${edge.source} ${String(edge.label)} ${edge.target}`}</span>
      ))}
      {children}
    </div>
  ),
  Background: () => <div data-testid="background" />,
  Controls: () => <div data-testid="controls" />,
}));

describe('ReferenceGraphView', () => {
  it('renders laid-out nodes and edges with background and controls', () => {
    renderInEnglish(<ReferenceGraphView graph={sampleGraph} onSelectNode={vi.fn()} />);

    expect(screen.getByRole('figure', { name: 'Reference graph' })).toBeInTheDocument();
    expect(screen.getByTestId('flow')).toHaveAttribute('data-fit-view', 'true');
    expect(screen.getByRole('button', { name: 'Temperature' })).toBeInTheDocument();
    expect(screen.getByText('ns=1;i=1001 HasComponent ns=1;i=1002')).toBeInTheDocument();
    expect(screen.getByTestId('background')).toBeInTheDocument();
    expect(screen.getByTestId('controls')).toBeInTheDocument();
  });

  it('says how many neighbors are not drawn', () => {
    const { unmount } = renderInEnglish(
      <ReferenceGraphView graph={{ ...sampleGraph, omitted: 950 }} onSelectNode={vi.fn()} />,
    );
    expect(screen.getByText('950 more connected nodes are not shown')).toBeInTheDocument();
    unmount();
    renderInJapanese(
      <ReferenceGraphView graph={{ ...sampleGraph, omitted: 950 }} onSelectNode={vi.fn()} />,
    );
    expect(
      screen.getByText('ほかに 950 個のつながったノードがあります（図には出していません）'),
    ).toBeInTheDocument();
  });

  it('does not mention omitted neighbors when all are drawn', () => {
    renderInEnglish(<ReferenceGraphView graph={sampleGraph} onSelectNode={vi.fn()} />);
    expect(screen.queryByText(/not shown/)).toBeNull();
  });

  it('selects nodes of the NodeSet when clicked', () => {
    const onSelectNode = vi.fn();
    renderInEnglish(<ReferenceGraphView graph={sampleGraph} onSelectNode={onSelectNode} />);

    fireEvent.click(screen.getByRole('button', { name: 'Temperature' }));
    expect(onSelectNode).toHaveBeenCalledWith('ns=1;i=1002');
  });

  it('ignores clicks on external nodes', () => {
    const onSelectNode = vi.fn();
    renderInEnglish(<ReferenceGraphView graph={sampleGraph} onSelectNode={onSelectNode} />);

    fireEvent.click(screen.getByRole('button', { name: 'Objects' }));
    expect(onSelectNode).not.toHaveBeenCalled();
  });

  it('labels the figure in Japanese', () => {
    renderInJapanese(<ReferenceGraphView graph={sampleGraph} onSelectNode={vi.fn()} />);
    expect(screen.getByRole('figure', { name: '参照関係図' })).toBeInTheDocument();
  });
});
