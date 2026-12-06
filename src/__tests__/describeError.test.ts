import { describe, it, expect } from 'vitest';
import { describeError } from '../i18n/describeError';
import { messages } from '../i18n/messages';

describe('describeError', () => {
  const notFound = {
    code: 'nodeNotFound',
    nodeId: 'ns=1;i=9',
    message: 'Node ns=1;i=9 was not found',
  };

  it('describes backend errors in the display language', () => {
    const describe = describeError(notFound);
    expect(describe(messages.en)).toBe('Node ns=1;i=9 was not found');
    expect(describe(messages.ja)).toBe('ノード ns=1;i=9 が見つかりません');
  });

  it('falls back to the English message for codes it does not know', () => {
    const describe = describeError({ code: 'somethingNew', message: 'Something new failed' });
    expect(describe(messages.ja)).toBe('Something new failed');
    expect(describe(messages.en)).toBe('Something new failed');
  });

  it('shows errors from the client and plain strings as they are', () => {
    expect(describeError(new Error('dialog unavailable'))(messages.ja)).toBe('dialog unavailable');
    expect(describeError('invalid args `edit`')(messages.ja)).toBe('invalid args `edit`');
    expect(describeError({ code: 1 })(messages.en)).toBe('[object Object]');
  });
});
