import { describe, it, expect } from 'vitest';
import { LANGUAGES, messages, type Messages } from '../i18n/messages';
import type { CommandError } from '../types/errors';
import type { ValidationIssue } from '../types/nodeset';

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
    // エラー・検証の問題・CSV の問題の文は種類ごとに別のテストで確かめる
    const byKind: (keyof Messages)[] = ['commandError', 'issue', 'csvProblem'];
    for (const key of keys.filter((key) => !byKind.includes(key))) {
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
      { code: 'noImportSource', message: '' },
      { code: 'nothingCopied', message: '' },
      { code: 'csvEmpty', message: '' },
      { code: 'noNodesToAdd', message: '' },
      { code: 'noNodeIdsToAssign', message: '' },
      { code: 'csvMissingColumn', column: 'BrowseName', message: '' },
      { code: 'csvUnterminatedQuote', line: '4', message: '' },
      { code: 'notSavedYet', message: '' },
      { code: 'emptyContent', message: '' },
      { code: 'nothingToUndo', message: '' },
      { code: 'nothingToRedo', message: '' },
      { code: 'emptyDataType', message: '' },
      { code: 'emptyReferenceType', message: '' },
      { code: 'emptySelection', message: '' },
      { code: 'emptyNamespaceUri', message: '' },
      { code: 'nodeNotFound', nodeId: 'ns=1;i=1', message: '' },
      { code: 'duplicateNodeId', nodeId: 'ns=1;i=1', message: '' },
      { code: 'parentNotFound', nodeId: 'ns=1;i=1', message: '' },
      { code: 'notAVariable', nodeId: 'ns=1;i=1', message: '' },
      { code: 'notAType', nodeId: 'ns=1;i=1', message: '' },
      { code: 'abstractType', nodeId: 'ns=1;i=1', message: '' },
      { code: 'supertypeCycle', nodeId: 'ns=1;i=1', message: '' },
      { code: 'notAnInstance', nodeId: 'ns=1;i=1', message: '' },
      { code: 'notAnObject', nodeId: 'ns=1;i=1', message: '' },
      { code: 'notAnEventType', nodeId: 'ns=1;i=1', message: '' },
      { code: 'notAStateMachine', nodeId: 'ns=1;i=1', message: '' },
      { code: 'notAState', nodeId: 'ns=1;i=1', message: '' },
      { code: 'initialStateExists', nodeId: 'ns=1;i=1', message: '' },
      { code: 'numberInUse', number: '3', message: '' },
      { code: 'childNameInUse', browseName: '1:Idle', message: '' },
      { code: 'translationNeedsLocale', message: '' },
      { code: 'noOwnNamespace', message: '' },
      { code: 'duplicateLocale', locale: 'ja', message: '' },
      { code: 'invalidSamplingInterval', value: 'fast', message: '' },
      { code: 'invalidRole', role: 'Nobody', message: '' },
      { code: 'duplicateRole', role: 'i=15680', message: '' },
      { code: 'noDefaultBrowseName', nodeId: 'ns=1;i=1', message: '' },
      { code: 'memberNotFound', nodeId: 'ns=1;i=1', browseName: '1:Flow', message: '' },
      { code: 'memberAlreadyExists', nodeId: 'ns=1;i=1', browseName: '1:Flow', message: '' },
      { code: 'placeholderNeedsName', browseName: '1:<Axis>', message: '' },
      { code: 'supertypeClassMismatch', nodeId: 'ns=1;i=1', supertype: 'ns=1;i=2', message: '' },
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
      { code: 'cannotMove', nodeId: 'ns=1;i=1', message: '' },
      { code: 'moveIntoOwnSubtree', nodeId: 'ns=1;i=1', message: '' },
      { code: 'cannotPasteInto', nodeId: 'ns=1;i=1', message: '' },
      { code: 'nodeIdOutsideModel', nodeId: 'ns=1;i=1', message: '' },
      { code: 'notNumericNodeId', nodeId: 'ns=1;i=1', message: '' },
      { code: 'noFreeNumbers', nodeId: 'ns=1;i=1', message: '' },
      { code: 'notATypeNode', nodeId: 'ns=1;i=1', message: '' },
      { code: 'noModellingRule', nodeId: 'ns=1;i=1', message: '' },
      { code: 'symmetricWithInverseName', nodeId: 'ns=1;i=1', message: '' },
      { code: 'lowAboveHigh', name: 'EURange', low: '5', high: '1', message: '' },
      { code: 'menuFailed', detail: 'gone', message: '' },
      { code: 'windowFailed', detail: 'no display', message: '' },
      { code: 'malformedXml', detail: 'bad tag', message: '' },
      { code: 'unexpectedRoot', element: 'Foo', message: '' },
      { code: 'notModelDesign', element: 'UANodeSet', message: '' },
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
      { code: 'duplicateNamespaceUri', uri: 'urn:a', message: '' },
      { code: 'namespaceInUse', index: '2', uri: 'urn:a', message: '' },
      { code: 'emptyModelUri', message: '' },
      { code: 'unknownModelUri', uri: 'urn:a', message: '' },
      { code: 'duplicateModelUri', uri: 'urn:a', message: '' },
      { code: 'invalidPublicationDate', value: 'soon', message: '' },
      { code: 'referenceNotLoaded', uri: 'urn:a', message: '' },
      { code: 'namespaceNotInModel', uri: 'urn:vendor', message: '' },
      { code: 'cloudNoApiKey', message: '' },
      { code: 'cloudUnauthorized', message: '' },
      { code: 'cloudNotFound', identifier: '7', message: '' },
      { code: 'cloudNoNodeSetXml', identifier: '7', message: '' },
      { code: 'cloudStatus', status: '500', message: '' },
      { code: 'cloudConnection', detail: 'offline', message: '' },
      { code: 'cloudInvalidResponse', detail: 'eof', message: '' },
      { code: 'cloudKeyStore', detail: 'locked', message: '' },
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

  it('says when a typed value is empty', () => {
    const empty = { code: 'invalidValue', typeName: 'Double', value: '', message: '' } as const;
    expect(messages.en.commandError(empty)).toBe('An empty value is not a valid Double value');
    expect(messages.ja.commandError(empty)).toBe('空の値は Double の値として正しくありません');
  });

  it('counts the differing nodes after a comparison', () => {
    expect(messages.en.compared('old.xml', 0)).toBe('Compared with old.xml: no differences');
    expect(messages.en.compared('old.xml', 1)).toBe('Compared with old.xml: 1 node differs');
    expect(messages.en.compared('old.xml', 3)).toBe('Compared with old.xml: 3 nodes differ');
    expect(messages.ja.compared('old.xml', 0)).toBe('old.xml と比べました（違いはありません）');
    expect(messages.ja.compared('old.xml', 3)).toBe(
      'old.xml と比べました（違いのあるノード 3 件）',
    );
  });

  it('describes validation issues in each language', () => {
    const duplicate = {
      kind: 'duplicateNodeId',
      nodeId: 'ns=1;i=1001',
      count: 2,
      message: '',
      severity: 'error',
    } as const;
    const unresolved = {
      kind: 'unresolvedReference',
      nodeId: 'ns=1;i=1001',
      referenceType: 'HasComponent',
      target: 'ns=1;i=9',
      message: '',
      severity: 'error',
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

  it('describes model issues in each language', () => {
    const base = { nodeId: 'ns=1;i=5', message: '', severity: 'warning' } as const;
    const issues = [
      { ...base, kind: 'missingTypeDefinition' },
      { ...base, kind: 'invalidTypeDefinition', typeDefinition: 'ns=1;i=2' },
      { ...base, kind: 'unknownDataType', dataType: 'Nope' },
      { ...base, kind: 'unknownDataType', dataType: 'Nope', field: 'X' },
      {
        ...base,
        kind: 'missingMandatoryChild',
        typeDefinition: 'ns=1;i=2',
        browseName: '1:Speed',
      },
      { ...base, kind: 'duplicateBrowseName', browseName: '1:Speed', count: 2 },
      {
        ...base,
        kind: 'declarationMismatch',
        declaration: 'ns=1;i=2',
        attribute: 'ValueRank',
        expected: '1',
        actual: '-1',
      },
      { ...base, kind: 'valueTypeMismatch', dataType: 'Double', valueType: 'String' },
      { ...base, kind: 'invalidRange', low: '100', high: '0' },
      { ...base, kind: 'missingModellingRule', parent: 'ns=1;i=2' },
    ] as const;

    expect(issues.map((issue) => messages.en.issue(issue))).toEqual([
      'ns=1;i=5 has no type definition',
      'The type definition ns=1;i=2 of ns=1;i=5 is not a matching type',
      'ns=1;i=5 uses the unknown DataType Nope',
      'ns=1;i=5 uses the unknown DataType Nope in field X',
      'ns=1;i=5 lacks the mandatory child 1:Speed of ns=1;i=2',
      'ns=1;i=5 has 2 children named 1:Speed',
      'The ValueRank -1 of ns=1;i=5 does not match 1 of its declaration ns=1;i=2',
      'The Value of ns=1;i=5 is written as String, which does not match its DataType Double',
      'The range of ns=1;i=5 has a low limit 100 above its high limit 0',
      'ns=1;i=5 is a child of the type or instance declaration ns=1;i=2 but has no ModellingRule',
    ]);
    expect(issues.map((issue) => messages.ja.issue(issue))).toEqual([
      'ns=1;i=5 に型定義（HasTypeDefinition）がありません',
      'ns=1;i=5 の型定義 ns=1;i=2 はノードの種類に合う型ではありません',
      'ns=1;i=5 の DataType Nope が見つかりません',
      'ns=1;i=5 のフィールド X の DataType Nope が見つかりません',
      'ns=1;i=5 に型 ns=1;i=2 の Mandatory な子 1:Speed がありません',
      'ns=1;i=5 の子に BrowseName 1:Speed が 2 個あります',
      'ns=1;i=5 の ValueRank -1 は、型の宣言 ns=1;i=2 の 1 と合いません',
      'ns=1;i=5 の Value は String として書かれていて、DataType Double と合いません',
      'ns=1;i=5 の範囲は下限 100 が上限 0 より大きくなっています',
      'ns=1;i=5 は型またはインスタンス宣言 ns=1;i=2 の子ですが、ModellingRule がありません',
    ]);
  });

  it('falls back to the backend message for issues it cannot translate', () => {
    const future = {
      kind: 'futureIssue',
      nodeId: 'ns=1;i=5',
      message: 'Something new',
    } as unknown as ValidationIssue;
    expect(messages.en.issue(future)).toBe('Something new');
    expect(messages.ja.issue(future)).toBe('Something new');
  });

  it('lists the content that will be lost in the data-loss dialog', () => {
    for (const t of [messages.en, messages.ja]) {
      expect(t.dataLossDialog(['Extensions', 'UAObject@Symbolic']).message).toContain(
        '• Extensions\n• UAObject@Symbolic',
      );
    }
  });
});
