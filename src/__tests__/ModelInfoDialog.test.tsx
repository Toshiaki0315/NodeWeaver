import { screen, fireEvent, within } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { ModelInfoDialog } from '../components/ModelInfoDialog';
import type { ModelTableEntry } from '../types/nodeset';

const BOILER = 'http://example.com/UA/Boiler/';
const DI = 'http://opcfoundation.org/UA/DI/';
const BASE = 'http://opcfoundation.org/UA/';

const boilerModel: ModelTableEntry = {
  modelUri: BOILER,
  version: '1.0.0',
  xmlSchemaUri: 'urn:schema',
  requiredModels: [{ modelUri: BASE, version: '1.05.07', publicationDate: '2026-07-30T00:00:00Z' }],
};

function renderDialog(
  namespaceUris: string[] = [BOILER],
  models: ModelTableEntry[] = [boilerModel],
  error?: string,
) {
  const onApply = vi.fn();
  const onCancel = vi.fn();
  const onAddNamespaceMetadata = vi.fn();
  renderInEnglish(
    <ModelInfoDialog
      namespaceUris={namespaceUris}
      models={models}
      error={error}
      onApply={onApply}
      onCancel={onCancel}
      onAddNamespaceMetadata={onAddNamespaceMetadata}
    />,
  );
  return { onApply, onCancel, onAddNamespaceMetadata };
}

function change(label: string, value: string, container: HTMLElement = document.body) {
  fireEvent.change(within(container).getByLabelText(label), { target: { value } });
}

function click(name: string, container: HTMLElement = document.body) {
  fireEvent.click(within(container).getByRole('button', { name }));
}

function modelGroup(uri: string) {
  return screen.getByRole('group', { name: `Model ${uri}` });
}

describe('ModelInfoDialog', () => {
  it('shows the namespaces and the models', () => {
    renderDialog([BOILER, DI]);
    expect(screen.getByRole('dialog', { name: 'Model info' })).toBeInTheDocument();
    expect(screen.getByLabelText('Namespace 1')).toHaveValue(BOILER);
    expect(screen.getByLabelText('Namespace 2')).toHaveValue(DI);
    // 削除できるのは末尾の名前空間だけ
    expect(screen.queryByRole('button', { name: 'Remove namespace 1' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Remove namespace 2' })).toBeInTheDocument();

    const model = modelGroup(BOILER);
    expect(within(model).getByLabelText('ModelUri')).toHaveValue(BOILER);
    expect(within(model).getByLabelText('Version')).toHaveValue('1.0.0');
    expect(within(model).getByLabelText('PublicationDate')).toHaveValue('');
    expect(within(model).getByLabelText('Required ModelUri 1')).toHaveValue(BASE);
    expect(within(model).getByLabelText('Required Version 1')).toHaveValue('1.05.07');
    expect(within(model).getByLabelText('Required PublicationDate 1')).toHaveValue(
      '2026-07-30T00:00:00Z',
    );
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
  });

  it('applies edited namespaces and models and keeps what it does not show', () => {
    const { onApply } = renderDialog();
    // 名前空間を書き換えると、その名前空間のモデルも追従する
    change('Namespace 1', 'http://example.com/UA/Steam/');
    click('Add namespace');
    change('Namespace 2', DI);
    const model = modelGroup('http://example.com/UA/Steam/');
    change('Version', '1.1.0', model);
    change('PublicationDate', '2026-12-01T00:00:00Z', model);
    click('Add required model', model);
    change('Required ModelUri 2', DI, model);
    change('Required Version 1', '', model);
    change('Required PublicationDate 2', ' 2025-11-01 ', model);
    click('Apply');

    expect(onApply).toHaveBeenCalledWith(
      ['http://example.com/UA/Steam/', DI],
      [
        {
          modelUri: 'http://example.com/UA/Steam/',
          version: '1.1.0',
          publicationDate: '2026-12-01T00:00:00Z',
          xmlSchemaUri: 'urn:schema',
          requiredModels: [
            { modelUri: BASE, version: undefined, publicationDate: '2026-07-30T00:00:00Z' },
            { modelUri: DI, version: undefined, publicationDate: '2025-11-01' },
          ],
        },
      ],
    );
  });

  it('removes the last namespace and required models', () => {
    const { onApply } = renderDialog([BOILER, DI]);
    click('Remove namespace 2');
    expect(screen.queryByLabelText('Namespace 2')).toBeNull();
    const model = modelGroup(BOILER);
    click('Remove required model 1', model);
    expect(within(model).getByText('No required models')).toBeInTheDocument();
    click('Apply');
    expect(onApply).toHaveBeenCalledWith(
      [BOILER],
      [{ ...boilerModel, publicationDate: undefined, requiredModels: [] }],
    );
  });

  it('adds a model for a namespace without one and removes models', () => {
    const { onApply } = renderDialog([BOILER, DI]);
    click('Add model');
    const di = modelGroup(DI);
    expect(within(di).getByLabelText('ModelUri')).toHaveValue(DI);
    // どの名前空間にもモデルがあれば、それ以上は追加できない
    expect(screen.getByRole('button', { name: 'Add model' })).toBeDisabled();
    click(`Remove model ${BOILER}`, modelGroup(BOILER));
    expect(screen.getByRole('button', { name: 'Add model' })).toBeEnabled();
    // ModelUri は名前空間から選ぶ
    fireEvent.change(within(di).getByLabelText('ModelUri'), { target: { value: BOILER } });
    expect(within(modelGroup(BOILER)).getByLabelText('ModelUri')).toHaveValue(BOILER);
    click('Apply');
    expect(onApply).toHaveBeenCalledWith(
      [BOILER, DI],
      [{ modelUri: BOILER, version: undefined, publicationDate: undefined, requiredModels: [] }],
    );
  });

  it('renames only the models of the namespace being edited', () => {
    const { onApply } = renderDialog([BASE, ''], [{ modelUri: BASE }]);
    // 入力の途中で、1 番の名前空間と同じ URI になる
    for (const uri of [BASE, `${BASE}M`, `${BASE}My/`]) {
      change('Namespace 2', uri);
    }
    click('Add model');
    change('Namespace 2', DI);
    click('Apply');
    expect(onApply).toHaveBeenCalledWith(
      [BASE, DI],
      [expect.objectContaining({ modelUri: BASE }), expect.objectContaining({ modelUri: DI })],
    );
  });

  it('follows the namespace chosen for a model, until that namespace is removed', () => {
    const { onApply } = renderDialog([BOILER, DI], [{ modelUri: BOILER }]);
    fireEvent.change(within(modelGroup(BOILER)).getByLabelText('ModelUri'), {
      target: { value: DI },
    });
    change('Namespace 1', 'urn:first');
    change('Namespace 2', 'urn:second');
    expect(modelGroup('urn:second')).toBeInTheDocument();
    click('Remove namespace 2');
    click('Add namespace');
    change('Namespace 2', 'urn:third');
    click('Apply');
    expect(onApply).toHaveBeenCalledWith(
      ['urn:first', 'urn:third'],
      [expect.objectContaining({ modelUri: 'urn:second' })],
    );
  });

  it('keeps a model whose URI is not a namespace selectable', () => {
    renderDialog([BOILER], [{ modelUri: 'urn:other' }]);
    expect(within(modelGroup('urn:other')).getByLabelText('ModelUri')).toHaveValue('urn:other');
  });

  it('says when there are no models and needs every URI before applying', () => {
    renderDialog([BOILER], []);
    expect(screen.getByText('No models')).toBeInTheDocument();
    click('Add namespace');
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
    change('Namespace 2', DI);
    click('Add model');
    click('Add required model', modelGroup(BOILER));
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
    change('Required ModelUri 1', BASE, modelGroup(BOILER));
    expect(screen.getByRole('button', { name: 'Apply' })).toBeEnabled();
  });

  it('shows the error and closes with Cancel or Escape', () => {
    const { onCancel } = renderDialog([BOILER], [boilerModel], 'Namespace 2 is in use');
    expect(screen.getByRole('alert')).toHaveTextContent('Namespace 2 is in use');
    click('Cancel');
    fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });
    expect(onCancel).toHaveBeenCalledTimes(2);
  });

  it('creates the NamespaceMetadata once the model info is applied', () => {
    const { onAddNamespaceMetadata } = renderDialog();
    const create = screen.getByRole('button', { name: 'Create NamespaceMetadata' });
    expect(create).toBeEnabled();
    // 適用していない変更があるうちは作れない
    change('Namespace 1', DI);
    expect(create).toBeDisabled();
    change('Namespace 1', BOILER);
    fireEvent.click(create);
    expect(onAddNamespaceMetadata).toHaveBeenCalledTimes(1);
  });

  it('cannot create the NamespaceMetadata without a namespace', () => {
    renderDialog([], []);
    expect(screen.getByRole('button', { name: 'Create NamespaceMetadata' })).toBeDisabled();
  });

  it('shows labels in Japanese', () => {
    renderInJapanese(
      <ModelInfoDialog namespaceUris={[]} models={[]} onApply={vi.fn()} onCancel={vi.fn()} />,
    );
    expect(screen.getByRole('dialog', { name: 'モデル情報' })).toBeInTheDocument();
    expect(screen.getByText('名前空間はありません')).toBeInTheDocument();
    expect(screen.getByText('モデルはありません')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: '名前空間を追加' }));
    expect(screen.getByLabelText('名前空間 1')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '名前空間 1 を削除' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'モデルを追加' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'NamespaceMetadata を作成' })).toBeDisabled();
    expect(screen.getByText(/Server の Namespaces の下に/)).toBeInTheDocument();
  });
});
