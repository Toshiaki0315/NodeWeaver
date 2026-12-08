import { fireEvent, screen, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { ReferenceNodeSetsDialog } from '../components/ReferenceNodeSetsDialog';
import type { MissingModel, ReferenceSummary } from '../types/nodeset';
import { DI_URI, diReferences } from './typeFixtures';

const missingModels: MissingModel[] = [
  { modelUri: DI_URI, version: '1.04.0', publicationDate: '2022-01-01T00:00:00Z' },
  {
    modelUri: 'http://opcfoundation.org/UA/Machinery/',
    publicationDate: '2022-01-01T00:00:00Z',
    loadedPublicationDate: '2021-03-09T00:00:00Z',
  },
  { modelUri: 'urn:other' },
];

function renderDialog(
  nodesets: ReferenceSummary[] = diReferences.nodesets,
  error?: string,
  missing: MissingModel[] = [],
) {
  const onLoad = vi.fn();
  const onRemove = vi.fn();
  const onClose = vi.fn();
  renderInEnglish(
    <ReferenceNodeSetsDialog
      nodesets={nodesets}
      missingModels={missing}
      error={error}
      onLoad={onLoad}
      onRemove={onRemove}
      onClose={onClose}
    />,
  );
  return {
    dialog: screen.getByRole('dialog', { name: 'Reference NodeSets' }),
    onLoad,
    onRemove,
    onClose,
  };
}

describe('ReferenceNodeSetsDialog', () => {
  it('marks the bundled base NodeSet, which cannot be removed', () => {
    const base: ReferenceSummary = {
      name: 'Opc.Ua.NodeSet2.xml',
      namespaceUri: 'http://opcfoundation.org/UA/',
      typeCount: 733,
      available: true,
      bundled: true,
    };
    const { dialog } = renderDialog([base, ...diReferences.nodesets]);
    const row = within(dialog).getByRole('row', { name: /Opc\.Ua\.NodeSet2\.xml/ });
    expect(within(row).getByText('Bundled')).toBeInTheDocument();
    expect(within(row).queryByRole('button')).toBeNull();
    expect(within(dialog).getAllByRole('button', { name: /^Remove / })).toHaveLength(
      diReferences.nodesets.length,
    );
  });

  it('lists the loaded NodeSets and whether their types can be used', () => {
    const { dialog } = renderDialog();
    const rows = within(dialog).getAllByRole('row');
    expect(rows).toHaveLength(3);
    expect(
      within(rows[1])
        .getAllByRole('cell')
        .map((cell) => cell.textContent),
    ).toEqual(['Opc.Ua.Di.NodeSet2.xml', DI_URI, '3', 'Available', 'Remove']);
    expect(rows[2]).toHaveTextContent('Add this namespace in Model info to use its types');
  });

  it('lists required models that are not loaded or older', () => {
    const { dialog } = renderDialog(diReferences.nodesets, undefined, missingModels);
    const section = within(dialog).getByRole('region', { name: 'Missing required models' });
    const items = within(section)
      .getAllByRole('listitem')
      .map((item) => item.textContent);
    expect(items).toEqual([
      `${DI_URI}Version 1.04.0, PublicationDate 2022-01-01Not loaded`,
      'http://opcfoundation.org/UA/Machinery/PublicationDate 2022-01-01The loaded NodeSet is older (2021-03-09)',
      'urn:otherNot loaded',
    ]);
  });

  it('shows no required models section when nothing is missing', () => {
    const { dialog } = renderDialog();
    expect(within(dialog).queryByRole('region')).toBeNull();
  });

  it('loads, removes and closes', () => {
    const { dialog, onLoad, onRemove, onClose } = renderDialog();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Load NodeSet…' }));
    expect(onLoad).toHaveBeenCalledTimes(1);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Remove Opc.Ua.Di.NodeSet2.xml' }));
    expect(onRemove).toHaveBeenCalledWith(DI_URI);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(2);
    fireEvent.keyDown(dialog, { key: 'Enter' });
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('says when nothing is loaded and shows why the last action failed', () => {
    const { dialog } = renderDialog([], 'Cannot read the file');
    expect(within(dialog).getByText('No reference NodeSets are loaded')).toBeInTheDocument();
    expect(within(dialog).queryByRole('table')).toBeNull();
    expect(within(dialog).getByRole('alert')).toHaveTextContent('Cannot read the file');
  });

  it('is shown in Japanese', () => {
    renderInJapanese(
      <ReferenceNodeSetsDialog
        nodesets={diReferences.nodesets}
        missingModels={missingModels}
        onLoad={vi.fn()}
        onRemove={vi.fn()}
        onClose={vi.fn()}
      />,
    );
    const dialog = screen.getByRole('dialog', { name: '参照 NodeSet' });
    expect(within(dialog).getByText('使用可能')).toBeInTheDocument();
    expect(
      within(dialog).getByRole('button', { name: 'Opc.Ua.Di.NodeSet2.xml を外す' }),
    ).toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: 'NodeSet を読み込む…' })).toBeInTheDocument();
    const section = within(dialog).getByRole('region', { name: '足りない RequiredModel' });
    expect(section).toHaveTextContent('読み込まれていません');
    expect(section).toHaveTextContent('読み込んだ NodeSet が古い版です（2021-03-09）');
  });
});
