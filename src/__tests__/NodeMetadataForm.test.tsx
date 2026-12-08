import { screen, fireEvent, within } from '@testing-library/react';
import { describe, it, expect, vi } from 'vitest';
import { renderInEnglish, renderInJapanese } from './i18n';
import { NodeMetadataForm } from '../components/NodeMetadataForm';
import type { UANode } from '../types/nodeset';

const pump: UANode = {
  nodeClass: 'Object',
  nodeId: 'ns=1;i=1',
  browseName: '1:Pump',
  displayName: { locale: 'en', text: 'Pump' },
  references: [],
  eventNotifier: 0,
  symbolicName: 'MainPump',
  releaseStatus: 'Draft',
  categories: ['Pumps', 'Rotating'],
  documentation: 'https://example.com/pump',
  additionalDisplayNames: [{ locale: 'ja', text: 'ポンプ' }],
  additionalDescriptions: [{ locale: 'ja', text: 'ポンプです' }],
};

const plain: UANode = {
  nodeClass: 'Object',
  nodeId: 'ns=1;i=2',
  browseName: '1:Valve',
  displayName: { text: 'Valve' },
  references: [],
  eventNotifier: 0,
};

function renderForm(node: UANode = pump) {
  const onUpdate = vi.fn();
  renderInEnglish(<NodeMetadataForm node={node} onUpdate={onUpdate} />);
  return onUpdate;
}

const apply = () => fireEvent.click(screen.getByRole('button', { name: 'Apply' }));

describe('NodeMetadataForm', () => {
  it('shows the metadata and translations of the node', () => {
    renderForm();
    expect(screen.getByRole('form', { name: 'More attributes' })).toBeInTheDocument();
    expect(screen.getByLabelText('SymbolicName')).toHaveValue('MainPump');
    expect(screen.getByLabelText('ReleaseStatus')).toHaveValue('Draft');
    expect(screen.getByLabelText('Category')).toHaveValue('Pumps, Rotating');
    expect(screen.getByLabelText('Documentation')).toHaveValue('https://example.com/pump');
    expect(screen.getByLabelText('DisplayName locale 1')).toHaveValue('ja');
    expect(screen.getByLabelText('DisplayName text 1')).toHaveValue('ポンプ');
    expect(screen.getByLabelText('Description text 1')).toHaveValue('ポンプです');
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
  });

  it('starts empty for a node without metadata', () => {
    renderForm(plain);
    expect(screen.getByLabelText('SymbolicName')).toHaveValue('');
    expect(screen.getByLabelText('ReleaseStatus')).toHaveValue('Released');
    expect(screen.queryByLabelText('DisplayName text 1')).toBeNull();
  });

  it('submits the edited metadata', () => {
    const onUpdate = renderForm(plain);
    fireEvent.change(screen.getByLabelText('SymbolicName'), { target: { value: ' Valve1 ' } });
    fireEvent.change(screen.getByLabelText('ReleaseStatus'), { target: { value: 'Deprecated' } });
    fireEvent.change(screen.getByLabelText('Category'), { target: { value: 'Valves, ,Inlet' } });
    fireEvent.change(screen.getByLabelText('Documentation'), { target: { value: 'doc.html' } });
    apply();
    expect(onUpdate).toHaveBeenCalledWith({
      symbolicName: 'Valve1',
      releaseStatus: 'Deprecated',
      categories: ['Valves', 'Inlet'],
      documentation: 'doc.html',
      displayNames: [],
      descriptions: [],
    });
  });

  it('adds, edits and removes translations', () => {
    const onUpdate = renderForm();
    fireEvent.click(screen.getByRole('button', { name: 'Add DisplayName translation' }));
    fireEvent.change(screen.getByLabelText('DisplayName locale 2'), { target: { value: 'de' } });
    fireEvent.change(screen.getByLabelText('DisplayName text 2'), { target: { value: 'Pumpe' } });
    fireEvent.click(screen.getByRole('button', { name: 'Remove DisplayName translation 1' }));
    fireEvent.click(screen.getByRole('button', { name: 'Add Description translation' }));
    fireEvent.change(screen.getByLabelText('Description locale 2'), { target: { value: ' de ' } });
    // 文が空の翻訳は送らない
    apply();
    expect(onUpdate).toHaveBeenCalledWith({
      symbolicName: 'MainPump',
      releaseStatus: 'Draft',
      categories: ['Pumps', 'Rotating'],
      documentation: 'https://example.com/pump',
      displayNames: [{ locale: 'de', text: 'Pumpe' }],
      descriptions: [{ locale: 'ja', text: 'ポンプです' }],
    });
  });

  it('clears metadata and does not submit unchanged values', () => {
    const onUpdate = renderForm();
    fireEvent.submit(screen.getByRole('form', { name: 'More attributes' }));
    expect(onUpdate).not.toHaveBeenCalled();
    fireEvent.change(screen.getByLabelText('SymbolicName'), { target: { value: '' } });
    fireEvent.change(screen.getByLabelText('Documentation'), { target: { value: ' ' } });
    apply();
    expect(onUpdate).toHaveBeenCalledWith(
      expect.objectContaining({ symbolicName: undefined, documentation: undefined }),
    );
  });

  it('shows its labels in Japanese', () => {
    renderInJapanese(<NodeMetadataForm node={pump} onUpdate={vi.fn()} />);
    const form = screen.getByRole('form', { name: 'そのほかの属性' });
    expect(within(form).getByRole('button', { name: 'DisplayName の翻訳を追加' })).toBeEnabled();
    expect(within(form).getByLabelText('DisplayName のロケール 1')).toHaveValue('ja');
    expect(within(form).getByLabelText('Description の文 1')).toHaveValue('ポンプです');
    expect(
      within(form).getByRole('button', { name: 'Description の翻訳 1 を削除' }),
    ).toBeInTheDocument();
  });
});
