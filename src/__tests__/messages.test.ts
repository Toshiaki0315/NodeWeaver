import { describe, it, expect } from 'vitest';
import { LANGUAGES, messages, type Messages } from '../i18n/messages';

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
    for (const key of keys) {
      const en = render(messages.en[key] as AnyMessage);
      const ja = render(messages.ja[key] as AnyMessage);
      expect(en, key).not.toBe('');
      expect(ja, key).not.toBe(en);
    }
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
