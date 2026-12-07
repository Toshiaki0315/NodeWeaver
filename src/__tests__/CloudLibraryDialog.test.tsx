import { fireEvent, screen, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { CloudLibraryDialog } from '../components/CloudLibraryDialog';
import type { CloudNodeSet } from '../types/nodeset';

const found: CloudNodeSet[] = [
  {
    identifier: 7,
    title: 'Devices',
    namespaceUri: 'http://opcfoundation.org/UA/DI/',
    version: '1.04.0',
    publicationDate: '2022-01-24',
    description: 'Device Integration',
  },
  { identifier: 9, title: 'urn:x', namespaceUri: 'urn:x' },
];

type Props = Parameters<typeof CloudLibraryDialog>[0];

function renderDialog(props: Partial<Props> = {}) {
  const handlers = {
    onSaveApiKey: vi.fn(),
    onSearch: vi.fn(),
    onLoadMore: vi.fn(),
    onUseAsReference: vi.fn(),
    onImportFrom: vi.fn(),
    onClose: vi.fn(),
  };
  renderInEnglish(
    <CloudLibraryDialog
      hasApiKey
      results={null}
      canLoadMore={false}
      busy={false}
      {...handlers}
      {...props}
    />,
  );
  return { dialog: screen.getByRole('dialog', { name: 'UA Cloud Library' }), ...handlers };
}

describe('CloudLibraryDialog', () => {
  it('asks for an API key before searching', () => {
    const { dialog, onSaveApiKey, onSearch } = renderDialog({ hasApiKey: false });
    expect(dialog).toHaveTextContent('No API key is set');
    expect(within(dialog).getByRole('button', { name: 'Search' })).toBeDisabled();
    expect(within(dialog).queryByRole('button', { name: 'Delete API key' })).toBeNull();
    const save = within(dialog).getByRole('button', { name: 'Save API key' });
    expect(save).toBeDisabled();
    const key = within(dialog).getByLabelText('API key');
    expect(key).toHaveAttribute('type', 'password');
    fireEvent.change(key, { target: { value: 'CL-secret' } });
    fireEvent.click(save);
    expect(onSaveApiKey).toHaveBeenCalledWith('CL-secret');
    // 保存したら欄を空にする
    expect(key).toHaveValue('');
    fireEvent.submit(within(dialog).getByRole('search'));
    expect(onSearch).not.toHaveBeenCalled();
  });

  it('searches and lists the found NodeSets', () => {
    const { dialog, onSearch, onSaveApiKey, onUseAsReference, onImportFrom, onLoadMore } =
      renderDialog({ results: found, canLoadMore: true });
    expect(dialog).toHaveTextContent('An API key is set');
    fireEvent.click(within(dialog).getByRole('button', { name: 'Delete API key' }));
    expect(onSaveApiKey).toHaveBeenCalledWith('');

    fireEvent.change(within(dialog).getByRole('searchbox', { name: 'Keywords' }), {
      target: { value: 'DI' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Search' }));
    expect(onSearch).toHaveBeenCalledWith('DI');

    const rows = within(dialog).getAllByRole('row');
    expect(rows).toHaveLength(3);
    expect(rows[1]).toHaveTextContent('Devices');
    expect(rows[1]).toHaveTextContent('http://opcfoundation.org/UA/DI/');
    expect(rows[1]).toHaveTextContent('1.04.0');
    expect(rows[1]).toHaveTextContent('2022-01-24');
    expect(within(rows[1]).getByText('Devices')).toHaveAttribute('title', 'Device Integration');
    fireEvent.click(within(dialog).getByRole('button', { name: 'Load Devices as a reference' }));
    expect(onUseAsReference).toHaveBeenCalledWith(found[0]);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Import nodes from urn:x' }));
    expect(onImportFrom).toHaveBeenCalledWith(found[1]);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Show more' }));
    expect(onLoadMore).toHaveBeenCalled();
  });

  it('shows progress, empty results and errors, and closes', () => {
    const { dialog, onClose } = renderDialog({ results: [], busy: true, error: 'Offline' });
    expect(within(dialog).getByRole('status')).toHaveTextContent('Contacting the UA Cloud Library');
    expect(within(dialog).getByRole('button', { name: 'Search' })).toBeDisabled();
    expect(dialog).toHaveTextContent('No NodeSets were found');
    expect(within(dialog).getByRole('alert')).toHaveTextContent('Offline');
    fireEvent.keyDown(dialog, { key: 'Escape' });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('is translated into Japanese', () => {
    renderInJapanese(
      <CloudLibraryDialog
        hasApiKey
        results={found}
        canLoadMore={false}
        busy={false}
        onSaveApiKey={vi.fn()}
        onSearch={vi.fn()}
        onLoadMore={vi.fn()}
        onUseAsReference={vi.fn()}
        onImportFrom={vi.fn()}
        onClose={vi.fn()}
      />,
    );
    const dialog = screen.getByRole('dialog', { name: 'UA Cloud Library で探す' });
    expect(dialog).toHaveTextContent('API キーは設定済みです');
    expect(
      within(dialog).getByRole('button', { name: 'Devices を参照用に読み込む' }),
    ).toHaveTextContent('参照用に読み込む');
    expect(within(dialog).getByRole('button', { name: 'urn:x からノードを取り込む' })).toBeEnabled();
  });
});
