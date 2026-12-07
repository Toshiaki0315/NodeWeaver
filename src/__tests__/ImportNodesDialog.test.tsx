import { fireEvent, screen, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { ImportNodesDialog } from '../components/ImportNodesDialog';
import type { ImportSource } from '../types/nodeset';
import { sampleOverview } from './fixtures';

const source: ImportSource = {
  name: 'Boilers.NodeSet2.xml',
  nodes: sampleOverview.nodes,
  tree: sampleOverview.tree,
};

function renderDialog(current: ImportSource | null = source, error?: string) {
  const onPickSource = vi.fn();
  const onImport = vi.fn();
  const onClose = vi.fn();
  renderInEnglish(
    <ImportNodesDialog
      source={current}
      parentCandidates={sampleOverview.nodes}
      error={error}
      onPickSource={onPickSource}
      onImport={onImport}
      onClose={onClose}
    />,
  );
  return {
    dialog: screen.getByRole('dialog', { name: 'Import nodes' }),
    onPickSource,
    onImport,
    onClose,
  };
}

describe('ImportNodesDialog', () => {
  it('asks for the NodeSet to import from first', () => {
    const { dialog, onPickSource } = renderDialog(null);
    expect(within(dialog).queryByRole('tree')).not.toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: 'Import' })).toBeDisabled();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Choose NodeSet…' }));
    expect(onPickSource).toHaveBeenCalled();
  });

  it('imports the chosen nodes to the default place', () => {
    const { dialog, onImport } = renderDialog();
    expect(dialog).toHaveTextContent('Boilers.NodeSet2.xml');
    const importButton = within(dialog).getByRole('button', { name: 'Import' });
    expect(importButton).toBeDisabled();

    fireEvent.click(within(dialog).getByRole('button', { name: 'Select SampleDevice' }));
    fireEvent.click(within(dialog).getByRole('button', { name: 'Select Reset' }), {
      metaKey: true,
    });
    expect(dialog).toHaveTextContent('2 nodes selected');
    fireEvent.click(importButton);
    expect(onImport).toHaveBeenCalledWith(['ns=1;i=1001', 'ns=1;i=2000'], null);
  });

  it('imports the chosen nodes under a parent', () => {
    const { dialog, onImport } = renderDialog();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Select Reset' }));
    fireEvent.change(within(dialog).getByLabelText('Parent'), {
      target: { value: ' ns=1;i=1001 ' },
    });
    fireEvent.change(within(dialog).getByLabelText('ReferenceType'), {
      target: { value: 'HasProperty' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Import' }));
    expect(onImport).toHaveBeenCalledWith(['ns=1;i=2000'], {
      parent: 'ns=1;i=1001',
      referenceType: 'HasProperty',
    });
  });

  it('forgets the chosen nodes when another NodeSet is chosen', () => {
    const onImport = vi.fn();
    const props = {
      parentCandidates: [],
      onPickSource: vi.fn(),
      onImport,
      onClose: vi.fn(),
    };
    const { rerender } = renderInEnglish(<ImportNodesDialog source={source} {...props} />);
    const dialog = screen.getByRole('dialog', { name: 'Import nodes' });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Select Reset' }));
    rerender(<ImportNodesDialog source={{ ...source, name: 'Other.xml' }} {...props} />);
    expect(within(dialog).getByRole('button', { name: 'Import' })).toBeDisabled();
    // Enter で送っても、選んでいなければ取り込まない
    fireEvent.submit(within(dialog).getByLabelText('Parent'));
    expect(onImport).not.toHaveBeenCalled();
  });

  it('shows why the last import failed and closes with Escape', () => {
    const { dialog, onClose } = renderDialog(source, 'Node ns=1;i=9 was not found');
    expect(within(dialog).getByRole('alert')).toHaveTextContent('Node ns=1;i=9 was not found');
    fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('is shown in Japanese', () => {
    renderInJapanese(
      <ImportNodesDialog
        source={source}
        parentCandidates={[]}
        onPickSource={vi.fn()}
        onImport={vi.fn()}
        onClose={vi.fn()}
      />,
    );
    const dialog = screen.getByRole('dialog', { name: 'ノードの取り込み' });
    expect(within(dialog).getByRole('button', { name: '取り込む' })).toBeDisabled();
    expect(within(dialog).getByRole('button', { name: '取り込み元を選ぶ…' })).toBeInTheDocument();
  });
});
