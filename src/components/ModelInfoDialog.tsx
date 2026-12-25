import { useId, useRef, useState, type FormEvent } from 'react';
import type { ModelTableEntry } from '../types/nodeset';
import { useI18n } from '../i18n/I18nProvider';
import { Dialog } from './Dialog';
import { ErrorText } from './ErrorText';

interface ModelInfoDialogProps {
  namespaceUris: string[];
  models: ModelTableEntry[];
  /** 前回の適用に失敗した理由 */
  error?: string;
  onApply: (namespaceUris: string[], models: ModelTableEntry[]) => void;
  onCancel: () => void;
  /** この NodeSet の名前空間の NamespaceMetadata を、適用済みのモデル情報から作る（更新する） */
  onAddNamespaceMetadata?: () => void;
}

/** 編集中の RequiredModel 1 行分。`entry` は元の行（画面に出さない属性を残すため） */
interface RequiredRow {
  key: number;
  entry: ModelTableEntry;
  modelUri: string;
  version: string;
  publicationDate: string;
}

/** 編集中の Model 1 つ分 */
interface ModelRow extends RequiredRow {
  /** ModelUri に選んでいる名前空間の位置（名前空間に無い URI なら null）。URI を書き換えると追従する */
  namespace: number | null;
  required: RequiredRow[];
}

function toRequiredRow(entry: ModelTableEntry, key: number): RequiredRow {
  return {
    key,
    entry,
    modelUri: entry.modelUri,
    version: entry.version ?? '',
    publicationDate: entry.publicationDate ?? '',
  };
}

/** `uri` の名前空間の位置（無ければ null） */
function namespaceOf(namespaces: string[], uri: string): number | null {
  const index = namespaces.indexOf(uri);
  return index >= 0 ? index : null;
}

function toModelRow(entry: ModelTableEntry, key: number, namespaces: string[]): ModelRow {
  return {
    ...toRequiredRow(entry, key),
    namespace: namespaceOf(namespaces, entry.modelUri),
    required: (entry.requiredModels ?? []).map((required, i) => toRequiredRow(required, i)),
  };
}

/** 行を ModelTableEntry に戻す。空の Version・PublicationDate は省く */
function toEntry(row: RequiredRow): ModelTableEntry {
  return {
    ...row.entry,
    modelUri: row.modelUri.trim(),
    version: row.version.trim() || undefined,
    publicationDate: row.publicationDate.trim() || undefined,
  };
}

function toModel(row: ModelRow): ModelTableEntry {
  return { ...toEntry(row), requiredModels: row.required.map(toEntry) };
}

/** 名前空間 URI とモデル表（Model・RequiredModel）を編集するダイアログ */
export function ModelInfoDialog({
  namespaceUris: initialUris,
  models: initialModels,
  error,
  onApply,
  onCancel,
  onAddNamespaceMetadata,
}: ModelInfoDialogProps) {
  const id = useId();
  const { t } = useI18n();
  const [namespaces, setNamespaces] = useState(initialUris);
  const [models, setModels] = useState<ModelRow[]>(() =>
    initialModels.map((model, i) => toModelRow(model, i, initialUris)),
  );
  const nextKey = useRef(1000);

  const editedModels = models.map(toModel);
  const changed =
    JSON.stringify([namespaces.map((uri) => uri.trim()), editedModels]) !==
    JSON.stringify([initialUris, initialModels.map((m, i) => toModel(toModelRow(m, i, initialUris)))]);
  const complete =
    namespaces.every((uri) => uri.trim() !== '') &&
    editedModels.every(
      (model) =>
        model.modelUri !== '' && (model.requiredModels ?? []).every((r) => r.modelUri !== ''),
    );
  const canApply = changed && complete;
  /** モデルがまだ無い名前空間（モデルを追加するときの ModelUri） */
  const freeNamespace = namespaces.find(
    (uri) => uri.trim() !== '' && !models.some((model) => model.modelUri === uri),
  );

  /**
   * 名前空間 URI を書き換え、その名前空間のモデルも追従させる。
   * 入力の途中でほかの名前空間と同じ URI になることがあるので、URI ではなく位置で見分ける
   */
  const renameNamespace = (index: number, uri: string) => {
    setNamespaces((current) => current.map((value, i) => (i === index ? uri : value)));
    setModels((current) =>
      current.map((model) => (model.namespace === index ? { ...model, modelUri: uri } : model)),
    );
  };

  /** 末尾の名前空間を消す。その名前空間のモデルは、名前空間に無い URI のモデルとして残す */
  const removeLastNamespace = () => {
    const last = namespaces.length - 1;
    setNamespaces((current) => current.slice(0, last));
    setModels((current) =>
      current.map((model) => (model.namespace === last ? { ...model, namespace: null } : model)),
    );
  };

  const updateModel = (index: number, change: (model: ModelRow) => ModelRow) =>
    setModels((current) => current.map((model, i) => (i === index ? change(model) : model)));

  const updateRequired = (index: number, row: number, change: Partial<RequiredRow>) =>
    updateModel(index, (model) => ({
      ...model,
      required: model.required.map((r, j) => (j === row ? { ...r, ...change } : r)),
    }));

  const addModel = (modelUri: string) =>
    setModels((current) => [...current, toModelRow({ modelUri }, nextKey.current++, namespaces)]);

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault();
    if (canApply) {
      onApply(
        namespaces.map((uri) => uri.trim()),
        editedModels,
      );
    }
  };

  return (
    <Dialog titleId={`${id}-title`} className="model-info-dialog" onClose={onCancel}>
      <form onSubmit={handleSubmit} aria-labelledby={`${id}-title`}>
        <h2 id={`${id}-title`}>{t.modelInfoTitle}</h2>

        <h3>{t.namespaces}</h3>
        {namespaces.length === 0 ? (
          <p className="placeholder">{t.noNamespaces}</p>
        ) : (
          <ol className="namespace-list">
            {namespaces.map((uri, i) => {
              const index = i + 1;
              return (
                <li key={i}>
                  <span className="namespace-index">ns={index}</span>
                  <input
                    aria-label={t.namespaceLabel(index)}
                    value={uri}
                    placeholder="http://example.com/UA/MyModel/"
                    onChange={(e) => renameNamespace(i, e.target.value)}
                  />
                  {/* 途中の名前空間を消すと NodeId の番号がずれるため、消せるのは末尾だけ */}
                  {index === namespaces.length && (
                    <button
                      type="button"
                      aria-label={t.removeNamespace(index)}
                      title={t.removeNamespace(index)}
                      onClick={removeLastNamespace}
                    >
                      ×
                    </button>
                  )}
                </li>
              );
            })}
          </ol>
        )}
        <div className="form-buttons">
          <button type="button" onClick={() => setNamespaces((current) => [...current, ''])}>
            {t.addNamespace}
          </button>
        </div>

        <h3>{t.models}</h3>
        {models.length === 0 && <p className="placeholder">{t.noModels}</p>}
        {models.map((model, i) => {
          const label = t.modelLabel(model.modelUri);
          // ModelUri は名前空間から選ぶ。名前空間に無い URI のモデルもそのまま選べるようにしておく
          const choices = [...new Set(namespaces.filter((uri) => uri.trim() !== ''))];
          if (!choices.includes(model.modelUri)) {
            choices.push(model.modelUri);
          }
          return (
            <fieldset key={model.key} className="model-entry" aria-label={label}>
              <div className="model-fields">
                <label>
                  ModelUri
                  <select
                    value={model.modelUri}
                    onChange={(e) =>
                      updateModel(i, (row) => ({
                        ...row,
                        modelUri: e.target.value,
                        namespace: namespaceOf(namespaces, e.target.value),
                      }))
                    }
                  >
                    {choices.map((uri) => (
                      <option key={uri} value={uri}>
                        {uri}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  Version
                  <input
                    value={model.version}
                    placeholder="1.0.0"
                    onChange={(e) =>
                      updateModel(i, (row) => ({ ...row, version: e.target.value }))
                    }
                  />
                </label>
                <label>
                  PublicationDate
                  <input
                    value={model.publicationDate}
                    placeholder="2026-07-30T00:00:00Z"
                    onChange={(e) =>
                      updateModel(i, (row) => ({ ...row, publicationDate: e.target.value }))
                    }
                  />
                </label>
                <button
                  type="button"
                  aria-label={t.removeModel(model.modelUri)}
                  title={t.removeModel(model.modelUri)}
                  onClick={() => setModels((current) => current.filter((_, j) => j !== i))}
                >
                  ×
                </button>
              </div>

              <h4>{t.requiredModels}</h4>
              {model.required.length === 0 ? (
                <p className="placeholder">{t.noRequiredModels}</p>
              ) : (
                <table>
                  <thead>
                    <tr>
                      <th>ModelUri</th>
                      <th>Version</th>
                      <th>PublicationDate</th>
                      <th>
                        <span className="visually-hidden">{t.actions}</span>
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {model.required.map((row, j) => {
                      const n = j + 1;
                      return (
                        <tr key={row.key}>
                          <td>
                            <input
                              aria-label={`Required ModelUri ${n}`}
                              value={row.modelUri}
                              placeholder="http://opcfoundation.org/UA/"
                              onChange={(e) => updateRequired(i, j, { modelUri: e.target.value })}
                            />
                          </td>
                          <td>
                            <input
                              aria-label={`Required Version ${n}`}
                              value={row.version}
                              onChange={(e) => updateRequired(i, j, { version: e.target.value })}
                            />
                          </td>
                          <td>
                            <input
                              aria-label={`Required PublicationDate ${n}`}
                              value={row.publicationDate}
                              onChange={(e) =>
                                updateRequired(i, j, { publicationDate: e.target.value })
                              }
                            />
                          </td>
                          <td>
                            <button
                              type="button"
                              aria-label={t.removeRequiredModel(n)}
                              title={t.removeRequiredModel(n)}
                              onClick={() =>
                                updateModel(i, (current) => ({
                                  ...current,
                                  required: current.required.filter((_, k) => k !== j),
                                }))
                              }
                            >
                              ×
                            </button>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              )}
              <div className="form-buttons">
                <button
                  type="button"
                  onClick={() =>
                    updateModel(i, (current) => ({
                      ...current,
                      required: [
                        ...current.required,
                        toRequiredRow({ modelUri: '' }, nextKey.current++),
                      ],
                    }))
                  }
                >
                  {t.addRequiredModel}
                </button>
              </div>
            </fieldset>
          );
        })}
        <div className="form-buttons">
          <button
            type="button"
            disabled={freeNamespace === undefined}
            onClick={freeNamespace === undefined ? undefined : () => addModel(freeNamespace)}
          >
            {t.addModel}
          </button>
        </div>

        <h3>NamespaceMetadata</h3>
        <p className="hint">{t.namespaceMetadataHelp}</p>
        <div className="form-buttons">
          {/* 適用済みのモデル情報から作るので、適用していない変更があるうちは作れない */}
          <button
            type="button"
            disabled={changed || initialUris.length === 0 || !onAddNamespaceMetadata}
            onClick={onAddNamespaceMetadata}
          >
            {t.addNamespaceMetadata}
          </button>
        </div>

        <ErrorText message={error} />
        <div className="dialog-buttons">
          <button type="button" onClick={onCancel}>
            {t.cancel}
          </button>
          <button type="submit" disabled={!canApply}>
            {t.apply}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
