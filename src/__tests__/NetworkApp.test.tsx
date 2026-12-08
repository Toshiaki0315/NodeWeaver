import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { renderInEnglish } from './i18n';
import { fitViewMock, setCenterMock } from './flowStub';
import { NetworkApp } from '../network/NetworkApp';
import {
  confirm,
  getNetworkGraph,
  onWindowFocus,
  pickImagePath,
  saveImage,
} from '../services/tauriClient';
import { renderPng } from '../network/exportImage';
import { LANGUAGE_STORAGE_KEY } from '../i18n/I18nProvider';
import { messages } from '../i18n/messages';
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
vi.mock('../services/tauriClient', () => ({
  getNetworkGraph: vi.fn(),
  onWindowFocus: vi.fn(),
  confirm: vi.fn(),
  pickImagePath: vi.fn(),
  saveImage: vi.fn(),
}));
vi.mock('../network/exportImage', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../network/exportImage')>()),
  renderPng: vi.fn(),
}));

const graphMock = vi.mocked(getNetworkGraph);
const focusMock = vi.mocked(onWindowFocus);
const confirmMock = vi.mocked(confirm);
const pickImageMock = vi.mocked(pickImagePath);
const saveImageMock = vi.mocked(saveImage);
const renderPngMock = vi.mocked(renderPng);
const unlisten = vi.fn();

const button = (name: string) => screen.getByRole('button', { name });
const nodeOf = (id: string) => screen.queryByTestId(`node ${id}`);

async function open(shown = '3 of 6 nodes shown') {
  renderInEnglish(<NetworkApp />);
  expect(await screen.findByText(shown)).toBeInTheDocument();
}

describe('NetworkApp', () => {
  beforeEach(() => {
    graphMock.mockReset().mockResolvedValue(pumpGraph);
    focusMock.mockReset().mockResolvedValue(unlisten);
    confirmMock.mockReset();
    pickImageMock.mockReset();
    saveImageMock.mockReset();
    renderPngMock.mockReset();
    unlisten.mockReset();
    fitViewMock.mockReset();
    setCenterMock.mockReset();
  });

  it('loads the graph and shows the root with its children', async () => {
    renderInEnglish(<NetworkApp />);
    expect(screen.getByRole('heading', { name: 'Network view' })).toBeInTheDocument();
    expect(screen.getByText('Loading the nodes…')).toBeInTheDocument();
    expect(button('Expand all')).toBeDisabled();
    expect(await screen.findByRole('figure', { name: 'Network of nodes' })).toBeInTheDocument();
    expect(screen.getByText('3 of 6 nodes shown')).toBeInTheDocument();
    expect(screen.queryByText('Loading the nodes…')).toBeNull();
    expect(screen.getByRole('group', { name: 'Legend' })).toBeInTheDocument();
    expect(screen.getByText('Click a node to see its details')).toBeInTheDocument();
    expect(screen.queryByText(/not loaded/)).toBeNull();
  });

  it('says why the graph could not be loaded, and loads it again when asked', async () => {
    const noDocument = { code: 'noDocument', message: '' } as const;
    graphMock.mockRejectedValueOnce(noDocument);
    renderInEnglish(<NetworkApp />);
    expect(await screen.findByRole('alert')).toHaveTextContent(
      messages.en.commandError(noDocument),
    );
    expect(screen.queryByText('Loading the nodes…')).toBeNull();
    fireEvent.click(button('Reload'));
    expect(await screen.findByText('3 of 6 nodes shown')).toBeInTheDocument();
    expect(screen.queryByRole('alert')).toBeNull();

    // 読み込み直しに失敗しても、表示していた図は残す
    graphMock.mockRejectedValueOnce(new Error('lost'));
    fireEvent.click(button('Reload'));
    expect(await screen.findByRole('alert')).toHaveTextContent('lost');
    expect(screen.getByText('3 of 6 nodes shown')).toBeInTheDocument();
  });

  it('expands or collapses the clicked node and shows its details', async () => {
    await open();
    fireEvent.click(screen.getByText('Objects'));
    expect(nodeOf(PUMP)).toBeInTheDocument();
    expect(screen.getByText('4 of 6 nodes shown')).toBeInTheDocument();
    const panel = screen.getByRole('complementary', { name: 'Properties' });
    expect(within(panel).getByRole('heading', { name: 'Objects' })).toBeInTheDocument();
    fireEvent.click(within(nodeOf(OBJECTS)!).getByText('Objects'));
    expect(nodeOf(PUMP)).toBeNull();
    fireEvent.click(button('pane'));
    expect(within(panel).getByText('Click a node to see its details')).toBeInTheDocument();
  });

  it('expands all, collapses all and rearranges', async () => {
    await open();
    fireEvent.click(button('Expand all'));
    expect(await screen.findByText('5 of 6 nodes shown')).toBeInTheDocument();
    expect(confirmMock).not.toHaveBeenCalled();
    fireEvent.click(button('Collapse all'));
    expect(screen.getByText('1 of 6 nodes shown')).toBeInTheDocument();
    const fitted = fitViewMock.mock.calls.length;
    fireEvent.click(button('Rearrange'));
    expect(fitViewMock).toHaveBeenCalledTimes(fitted + 1);
  });

  it('asks before expanding more than 1000 nodes', async () => {
    const leaves = Array.from({ length: 1001 }, (_, i) => `L${i}`);
    graphMock.mockResolvedValue(
      graph(
        ['R', 'M', ...leaves],
        [['R', 'M', 'HasComponent'], ...leaves.map((leaf) => ['M', leaf, 'HasComponent'] as [string, string, string])],
        ['R'],
      ),
    );
    await open('2 of 1003 nodes shown');
    confirmMock.mockResolvedValueOnce(false);
    fireEvent.click(button('Expand all'));
    await waitFor(() =>
      expect(confirmMock).toHaveBeenCalledWith(messages.en.network.expandAllDialog(1003)),
    );
    expect(screen.getByText('2 of 1003 nodes shown')).toBeInTheDocument();
    confirmMock.mockResolvedValueOnce(true);
    fireEvent.click(button('Expand all'));
    expect(await screen.findByText('1003 of 1003 nodes shown')).toBeInTheDocument();
  });

  it('shows and centers the node chosen in the search box', async () => {
    await open();
    fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'spe' } });
    fireEvent.mouseDown(screen.getByRole('option'));
    expect(nodeOf(SPEED)).toBeInTheDocument();
    expect(nodeOf(SPEED)!.querySelector('.network-selected')).not.toBeNull();
    expect(screen.getByRole('heading', { name: 'Speed' })).toBeInTheDocument();
    expect(setCenterMock).toHaveBeenCalledTimes(1);
  });

  it('shows the other end of a reference chosen in the details', async () => {
    await open();
    fireEvent.click(screen.getByText('Objects'));
    fireEvent.click(within(nodeOf(PUMP)!).getByText('Pump'));
    fireEvent.click(button('Show BaseObjectType'));
    expect(nodeOf(BASE_OBJECT_TYPE)).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'BaseObjectType' })).toBeInTheDocument();
    expect(setCenterMock).toHaveBeenCalledTimes(1);
    fireEvent.click(button('Show Pump'));
    expect(setCenterMock).toHaveBeenCalledTimes(2);
  });

  it('exports the nodes that are shown as a PNG', async () => {
    renderInEnglish(<NetworkApp />);
    expect(button('Export PNG…')).toBeDisabled();
    await screen.findByText('3 of 6 nodes shown');
    // 選択による強調は画像に入れない
    fireEvent.click(screen.getByText('Types'));

    pickImageMock.mockResolvedValueOnce(null);
    fireEvent.click(button('Export PNG…'));
    await waitFor(() => expect(pickImageMock).toHaveBeenCalledWith('network.png'));
    expect(renderPngMock).not.toHaveBeenCalled();

    const png = new Uint8Array([1, 2, 3]);
    pickImageMock.mockResolvedValueOnce('/out/pump.png');
    renderPngMock.mockResolvedValueOnce(png);
    saveImageMock.mockResolvedValueOnce(undefined);
    fireEvent.click(button('Export PNG…'));
    expect(await screen.findByRole('status')).toHaveTextContent('Exported pump.png');
    expect(saveImageMock).toHaveBeenCalledWith('/out/pump.png', png);
    const { content } = renderPngMock.mock.calls[0][0];
    expect(content.match(/<ellipse /g)).toHaveLength(3);
    expect(content).toContain('>Objects</text>');
    expect(content).not.toContain('opacity="0.15"');

    pickImageMock.mockResolvedValueOnce('/out/pump.png');
    renderPngMock.mockRejectedValueOnce(new Error('The image could not be drawn'));
    fireEvent.click(button('Export PNG…'));
    expect(await screen.findByRole('alert')).toHaveTextContent('The image could not be drawn');
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('remembers where a node was dragged to', async () => {
    await open();
    fireEvent.click(button(`drag ${ROOT}`));
    expect(nodeOf(ROOT)).toHaveAttribute('data-x', '11');
  });

  it('loads the graph again when the window gets focus, keeping what was expanded', async () => {
    const { unmount } = renderInEnglish(<NetworkApp />);
    await screen.findByText('3 of 6 nodes shown');
    fireEvent.click(screen.getByText('Objects'));
    graphMock.mockResolvedValueOnce({ ...pumpGraph, unresolved: 2 });
    await act(async () => focusMock.mock.calls[0][0]());
    expect(graphMock).toHaveBeenCalledTimes(2);
    expect(screen.getByText('4 of 6 nodes shown')).toBeInTheDocument();
    expect(
      screen.getByText('2 references point to nodes that are not loaded'),
    ).toBeInTheDocument();
    unmount();
    expect(unlisten).toHaveBeenCalledTimes(1);
  });

  it('works when the window focus cannot be watched', async () => {
    focusMock.mockRejectedValueOnce(new Error('no Tauri'));
    await open();
  });

  it('follows the language chosen in the main window', async () => {
    await open();
    const change = (key: string, newValue: string | null) =>
      act(() => {
        window.dispatchEvent(new StorageEvent('storage', { key, newValue }));
      });
    change('other', 'ja');
    change(LANGUAGE_STORAGE_KEY, 'xx');
    expect(screen.getByRole('heading', { name: 'Network view' })).toBeInTheDocument();
    change(LANGUAGE_STORAGE_KEY, 'ja');
    expect(screen.getByRole('heading', { name: 'ネットワーク図' })).toBeInTheDocument();
    expect(button('すべて展開')).toBeInTheDocument();
  });
});
