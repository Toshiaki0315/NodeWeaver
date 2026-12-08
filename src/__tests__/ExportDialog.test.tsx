import { fireEvent, screen, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { ExportDialog } from '../components/ExportDialog';

function renderDialog(selectedCount: number, error?: string) {
  const onExport = vi.fn();
  const onClose = vi.fn();
  renderInEnglish(
    <ExportDialog
      selectedCount={selectedCount}
      error={error}
      onExport={onExport}
      onClose={onClose}
    />,
  );
  return { dialog: screen.getByRole('dialog', { name: 'Export nodes' }), onExport, onClose };
}

describe('ExportDialog', () => {
  it('exports the selected nodes as CSV by default', () => {
    const { dialog, onExport } = renderDialog(2);
    expect(
      within(dialog).getByRole('radio', { name: 'Selected nodes and their descendants (2)' }),
    ).toBeChecked();
    expect(within(dialog).getByRole('radio', { name: 'CSV' })).toBeChecked();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
    expect(onExport).toHaveBeenCalledWith('selected', 'csv', []);
  });

  it('exports every node when nothing is selected', () => {
    const { dialog, onExport } = renderDialog(0);
    expect(
      within(dialog).getByRole('radio', { name: 'Selected nodes and their descendants (0)' }),
    ).toBeDisabled();
    expect(within(dialog).getByRole('radio', { name: 'All nodes' })).toBeChecked();
    fireEvent.click(within(dialog).getByRole('radio', { name: 'Markdown' }));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
    expect(onExport).toHaveBeenCalledWith('all', 'markdown', []);
  });

  it('exports the selected nodes with their dependencies as a NodeSet', () => {
    const { dialog, onExport } = renderDialog(1);
    expect(within(dialog).getByText(/NodeSet2 XML also writes the nodes they depend on/)).toBeVisible();
    fireEvent.click(within(dialog).getByRole('radio', { name: 'NodeSet2 XML' }));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
    expect(onExport).toHaveBeenCalledWith('selected', 'nodeSet', []);
  });

  it('exports the DataTypes as an XML Schema or a JSON Schema', () => {
    const { dialog, onExport } = renderDialog(1);
    expect(within(dialog).getByText(/XML Schema and JSON Schema describe the DataTypes/)).toBeVisible();
    fireEvent.click(within(dialog).getByRole('radio', { name: 'XML Schema (XSD)' }));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
    fireEvent.click(within(dialog).getByRole('radio', { name: 'JSON Schema' }));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
    expect(onExport.mock.calls).toEqual([
      ['selected', 'xmlSchema', []],
      ['selected', 'jsonSchema', []],
    ]);
  });

  it('exports the DataTypes as an OPC Binary type dictionary', () => {
    const { dialog, onExport } = renderDialog(1);
    expect(
      within(dialog).getByText(/Binary Schema is the type dictionary \(\.bsd\)/),
    ).toBeVisible();
    fireEvent.click(within(dialog).getByRole('radio', { name: 'Binary Schema (BSD)' }));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
    expect(onExport).toHaveBeenCalledWith('selected', 'binarySchema', []);
  });

  it('exports the nodes as a UA-ModelCompiler ModelDesign', () => {
    const { dialog, onExport } = renderDialog(1);
    expect(within(dialog).getByText(/ModelDesign XML is the input of UA-ModelCompiler/)).toBeVisible();
    fireEvent.click(within(dialog).getByRole('radio', { name: 'ModelDesign XML' }));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
    expect(onExport).toHaveBeenCalledWith('selected', 'modelDesign', []);
  });

  it('can switch between the selected nodes and all nodes', () => {
    const { dialog, onExport } = renderDialog(1);
    fireEvent.click(within(dialog).getByRole('radio', { name: 'All nodes' }));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
    fireEvent.click(
      within(dialog).getByRole('radio', { name: 'Selected nodes and their descendants (1)' }),
    );
    fireEvent.click(within(dialog).getByRole('radio', { name: 'CSV' }));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
    expect(onExport.mock.calls).toEqual([
      ['all', 'csv', []],
      ['selected', 'csv', []],
    ]);
  });

  it('leaves out Draft or Deprecated nodes', () => {
    const onExport = vi.fn();
    renderInEnglish(
      <ExportDialog
        selectedCount={0}
        releaseCounts={{ Draft: 2, Deprecated: 1 }}
        onExport={onExport}
        onClose={vi.fn()}
      />,
    );
    const dialog = screen.getByRole('dialog', { name: 'Export nodes' });
    const draft = within(dialog).getByRole('checkbox', { name: 'Include Draft nodes (2)' });
    const deprecated = within(dialog).getByRole('checkbox', {
      name: 'Include Deprecated nodes (1)',
    });
    expect(draft).toBeChecked();
    expect(deprecated).toBeChecked();
    fireEvent.click(deprecated);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
    fireEvent.click(draft);
    fireEvent.click(deprecated);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Export…' }));
    expect(onExport.mock.calls).toEqual([
      ['all', 'csv', ['Deprecated']],
      ['all', 'csv', ['Draft']],
    ]);
  });

  it('shows why exporting failed and closes with Escape', () => {
    const { dialog, onClose } = renderDialog(1, 'You do not have permission to write /a.csv');
    expect(within(dialog).getByRole('alert')).toHaveTextContent('permission');
    fireEvent.keyDown(dialog, { key: 'Escape' });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('is shown in Japanese', () => {
    renderInJapanese(<ExportDialog selectedCount={3} onExport={vi.fn()} onClose={vi.fn()} />);
    const dialog = screen.getByRole('dialog', { name: 'ノードの書き出し' });
    expect(
      within(dialog).getByRole('radio', { name: '選んだノードとその子孫（3 件）' }),
    ).toBeChecked();
    expect(within(dialog).getByRole('button', { name: '書き出す…' })).toBeInTheDocument();
    expect(within(dialog).getByRole('checkbox', { name: 'Draft のノードを含める（0 件）' })).toBeChecked();
  });
});
