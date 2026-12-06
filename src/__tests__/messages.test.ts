import { describe, it, expect } from 'vitest';
import { LANGUAGES, messages, type Messages } from '../i18n/messages';
import type { CommandError } from '../types/errors';

type AnyMessage = string | ((...args: unknown[]) => unknown);

/** 文字列はそのまま、関数はサンプル引数で呼んだ結果を比較用の文字列にする */
function render(message: AnyMessage): string {
  const value = typeof message === 'function' ? message(['X'], ['Y'], ['Z']) : message;
  return typeof value === 'string' ? value : JSON.stringify(value);
}

describe('messages', () => {
  it('offers Japanese and English, Japanese first', () => {
    expect(LANGUAGES.map(({ code }) => code)).toEqual(['ja', 'en']);
    expect(LANGUAGES.map(({ label }) => label)).toEqual(['日本語', 'English']);
  });

  it('translates every message', () => {
    const keys = Object.keys(messages.en) as (keyof Messages)[];
    expect(Object.keys(messages.ja).sort()).toEqual([...keys].sort());
    // エラーの文は種類ごとに下のテストで確かめる
    for (const key of keys.filter((key) => key !== 'commandError')) {
      const en = render(messages.en[key] as AnyMessage);
      const ja = render(messages.ja[key] as AnyMessage);
      expect(en, key).not.toBe('');
      expect(ja, key).not.toBe(en);
    }
  });

  it('describes every backend error in each language', () => {
    const file = { path: '/m/a.xml', detail: 'os error' };
    const reference = { nodeId: 'ns=1;i=1', referenceType: 'Organizes', target: 'ns=1;i=2' };
    const errors: CommandError[] = [
      { code: 'readFailed', ...file, reason: 'notFound', message: '' },
      { code: 'readFailed', ...file, reason: 'permissionDenied', message: '' },
      { code: 'readFailed', ...file, reason: 'other', message: '' },
      { code: 'writeFailed', ...file, reason: 'notFound', message: '' },
      { code: 'writeFailed', ...file, reason: 'permissionDenied', message: '' },
      { code: 'writeFailed', ...file, reason: 'other', message: '' },
      { code: 'noDocument', message: '' },
      { code: 'notSavedYet', message: '' },
      { code: 'emptyContent', message: '' },
      { code: 'nothingToUndo', message: '' },
      { code: 'nothingToRedo', message: '' },
      { code: 'emptyDataType', message: '' },
      { code: 'emptyReferenceType', message: '' },
      { code: 'emptyNamespaceUri', message: '' },
      { code: 'nodeNotFound', nodeId: 'ns=1;i=1', message: '' },
      { code: 'duplicateNodeId', nodeId: 'ns=1;i=1', message: '' },
      { code: 'parentNotFound', nodeId: 'ns=1;i=1', message: '' },
      { code: 'notAVariable', nodeId: 'ns=1;i=1', message: '' },
      { code: 'notAType', nodeId: 'ns=1;i=1', message: '' },
      { code: 'abstractType', nodeId: 'ns=1;i=1', message: '' },
      { code: 'notAMethod', nodeId: 'ns=1;i=1', message: '' },
      { code: 'emptyArgumentName', message: '' },
      { code: 'duplicateArgumentName', name: 'Speed', message: '' },
      { code: 'invalidDataType', dataType: 'Speedy', message: '' },
      { code: 'notADataType', nodeId: 'ns=1;i=1', message: '' },
      { code: 'noDefinition', nodeId: 'ns=1;i=1', message: '' },
      { code: 'emptyFieldName', message: '' },
      { code: 'duplicateFieldName', name: 'X', message: '' },
      { code: 'missingFieldValue', name: 'X', message: '' },
      { code: 'duplicateFieldValue', value: '2', message: '' },
      { code: 'enumStringsNeedSequentialValues', message: '' },
      { code: 'targetNotFound', nodeId: 'ns=1;i=1', message: '' },
      { code: 'menuFailed', detail: 'gone', message: '' },
      { code: 'malformedXml', detail: 'bad tag', message: '' },
      { code: 'unexpectedRoot', element: 'Foo', message: '' },
      { code: 'missingAttribute', element: 'UAObject', attribute: 'NodeId', message: '' },
      {
        code: 'invalidAttribute',
        element: 'UAVariable',
        attribute: 'ValueRank',
        value: 'x',
        message: '',
      },
      { code: 'invalidNodeId', value: 'q', message: '' },
      { code: 'invalidQualifiedName', value: 'q', message: '' },
      { code: 'invalidArrayDimensions', value: 'a', message: '' },
      { code: 'noTopLevelPlacement', nodeClass: 'Method', message: '' },
      { code: 'invalidValueRank', valueRank: '-9', message: '' },
      { code: 'unsupportedValue', dataType: 'Guid', message: '' },
      { code: 'invalidValue', typeName: 'Double', value: 'abc', message: '' },
      { code: 'duplicateReference', ...reference, message: '' },
      { code: 'referenceNotFound', ...reference, message: '' },
      { code: 'reservedNamespaceUri', uri: 'http://opcfoundation.org/UA/', message: '' },
    ];
    const seen = new Set<string>();
    for (const error of errors) {
      const en = messages.en.commandError(error);
      const ja = messages.ja.commandError(error);
      expect(en, error.code).toMatch(/\S/);
      expect(ja, error.code).not.toBe(en);
      seen.add(en);
    }
    expect(seen.size, 'each error has its own sentence').toBe(errors.length);

    expect(
      messages.ja.commandError({
        code: 'invalidValue',
        typeName: 'Double',
        value: 'abc',
        message: '',
      }),
    ).toBe('abc は Double の値として正しくありません');
    expect(messages.en.commandError(errors[1])).toBe('You do not have permission to read /m/a.xml');
    expect(messages.ja.commandError(errors[2])).toBe('/m/a.xml を読み込めませんでした: os error');
  });

  it('describes validation issues in each language', () => {
    const duplicate = {
      kind: 'duplicateNodeId',
      nodeId: 'ns=1;i=1001',
      count: 2,
      message: '',
    } as const;
    const unresolved = {
      kind: 'unresolvedReference',
      nodeId: 'ns=1;i=1001',
      referenceType: 'HasComponent',
      target: 'ns=1;i=9',
      message: '',
    } as const;

    expect(messages.en.issue(duplicate)).toBe('NodeId ns=1;i=1001 is defined 2 times');
    expect(messages.en.issue(unresolved)).toBe(
      'ns=1;i=1001 has a HasComponent reference to missing node ns=1;i=9',
    );
    expect(messages.ja.issue(duplicate)).toBe('NodeId ns=1;i=1001 が 2 回定義されています');
    expect(messages.ja.issue(unresolved)).toBe(
      'ns=1;i=1001 の HasComponent 参照先 ns=1;i=9 が見つかりません',
    );
  });

  it('lists the content that will be lost in the data-loss dialog', () => {
    for (const t of [messages.en, messages.ja]) {
      expect(t.dataLossDialog(['Extensions', 'UAObject@Symbolic']).message).toContain(
        '• Extensions\n• UAObject@Symbolic',
      );
    }
  });
});
