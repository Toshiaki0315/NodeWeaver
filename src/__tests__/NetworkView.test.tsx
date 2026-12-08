import { fireEvent, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { renderInEnglish, renderInJapanese } from './i18n';
import { fitViewMock, flowToScreenMock, setCenterMock } from './flowStub';
import { NetworkView } from '../network/NetworkView';
import { NODE_HEIGHT, NODE_WIDTH, EDGE_LABEL_LIMIT } from '../network/elements';
import { openGraph, relayout, toggleNode, type NetworkState } from '../network/state';
import { graph, OBJECTS, PUMP, pumpGraph, ROOT, TYPES } from './networkFixtures';

vi.mock('@xyflow/react', async (importOriginal) =>
  (await import('./flowStub')).flowStub(await importOriginal<typeof import('@xyflow/react')>()),
);

const handlers = () => ({ onNodeClick: vi.fn(), onPaneClick: vi.fn(), onMove: vi.fn() });
const view = (
  state: NetworkState,
  rest: Partial<Parameters<typeof NetworkView>[0]> = {},
  on = handlers(),
) => <NetworkView state={state} selectedId={null} focus={null} {...on} {...rest} />;

describe('NetworkView', () => {
  beforeEach(() => {
    fitViewMock.mockReset();
    setCenterMock.mockReset();
  });

  it('draws the visible nodes and their references, fitted to the window', () => {
    renderInJapanese(view(openGraph(pumpGraph)));
    expect(screen.getByRole('figure', { name: 'ノードのネットワーク図' })).toBeInTheDocument();
    expect(screen.getByTestId('flow')).toHaveAttribute('data-fit-view', 'true');
    expect(screen.getByTestId(`node ${ROOT}`)).toHaveTextContent('Root (ルート)');
    expect(screen.getByTestId(`node ${OBJECTS}`)).toHaveTextContent('＋1');
    expect(screen.getAllByTestId('edge').map((edge) => edge.textContent)).toEqual([
      `${ROOT} Organizes ${OBJECTS}`,
      `${ROOT} Organizes ${TYPES}`,
    ]);
    expect(screen.getByTestId('background')).toBeInTheDocument();
    // 左下の凡例に隠れないよう、拡大・縮小のボタンは右上に置く
    expect(screen.getByTestId('controls')).toHaveAttribute('data-position', 'top-right');
    expect(screen.queryByText(/参照型の名前/)).toBeNull();
  });

  it('reports clicks on nodes and on the background, and where a node was dragged to', () => {
    const on = handlers();
    renderInEnglish(view(openGraph(pumpGraph), {}, on));
    fireEvent.click(screen.getByText('Objects'));
    expect(on.onNodeClick).toHaveBeenCalledWith(OBJECTS);
    fireEvent.click(screen.getByRole('button', { name: 'pane' }));
    expect(on.onPaneClick).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole('button', { name: `drag ${TYPES}` }));
    expect(on.onMove).toHaveBeenCalledWith(TYPES, { x: 11, y: 22 });
  });

  it('highlights the selected node', () => {
    const { container } = renderInEnglish(view(openGraph(pumpGraph), { selectedId: OBJECTS }));
    expect(container.querySelectorAll('.network-selected')).toHaveLength(1);
    expect(container.querySelectorAll('.network-dimmed')).toHaveLength(1);
  });

  it('fits the view again after everything is rearranged', () => {
    const state = openGraph(pumpGraph);
    const { rerender } = renderInEnglish(view(state));
    const fitted = fitViewMock.mock.calls.length;
    rerender(view({ ...state }));
    expect(fitViewMock).toHaveBeenCalledTimes(fitted);
    rerender(view(relayout(state)));
    expect(fitViewMock).toHaveBeenCalledTimes(fitted + 1);
  });

  it('fits the view when newly shown nodes are outside the window', () => {
    const state = openGraph(pumpGraph);
    const { rerender } = renderInEnglish(view(state));
    const fitted = fitViewMock.mock.calls.length;
    // jsdom では図の領域の大きさが 0 なので、原点に重ならないノードは画面の外にある
    flowToScreenMock.mockImplementation(() => ({ x: 0, y: 0 }));
    rerender(view(toggleNode(state, OBJECTS)));
    expect(fitViewMock).toHaveBeenCalledTimes(fitted);
    flowToScreenMock.mockImplementation((position) => position);
    rerender(view(toggleNode(toggleNode(state, OBJECTS), PUMP)));
    expect(fitViewMock).toHaveBeenCalledTimes(fitted + 1);
  });

  it('moves to the node that should be shown', () => {
    const state = openGraph(pumpGraph);
    const { rerender } = renderInEnglish(view(state));
    expect(setCenterMock).not.toHaveBeenCalled();
    rerender(view(state, { focus: { id: OBJECTS, count: 1 } }));
    const { x, y } = state.positions.get(OBJECTS)!;
    expect(setCenterMock).toHaveBeenCalledWith(
      x + NODE_WIDTH / 2,
      y + NODE_HEIGHT / 2,
      expect.objectContaining({ zoom: 1 }),
    );
    rerender(view(state, { focus: { id: 'gone', count: 2 } }));
    expect(setCenterMock).toHaveBeenCalledTimes(1);
  });

  it('moves to the node instead of fitting the view when both are due', () => {
    const state = openGraph(pumpGraph);
    const { rerender } = renderInEnglish(view(state));
    const fitted = fitViewMock.mock.calls.length;
    rerender(view(relayout(state), { focus: { id: OBJECTS, count: 1 } }));
    expect(setCenterMock).toHaveBeenCalledTimes(1);
    expect(fitViewMock).toHaveBeenCalledTimes(fitted);
  });

  it('says when the reference names are hidden', () => {
    const children = Array.from({ length: EDGE_LABEL_LIMIT + 1 }, (_, i) => `C${i}`);
    const wide = graph(
      ['R', ...children],
      children.map((child) => ['R', child, 'HasComponent']),
      ['R'],
    );
    renderInEnglish(view(openGraph(wide)));
    expect(
      screen.getByText('Reference names are hidden while many references are shown'),
    ).toBeInTheDocument();
  });
});
