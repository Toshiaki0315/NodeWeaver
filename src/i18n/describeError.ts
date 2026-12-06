import { isCommandError } from '../types/errors';
import type { Messages } from './messages';

/** 表示言語の文言から作る文（言語を切り替えると作り直す） */
export type Localized = (t: Messages) => string;

/**
 * 失敗の理由を表示する文。Backend のエラーは表示言語で組み立て、
 * それ以外（クライアントの Error や Tauri の文字列）はそのまま表示する
 */
export function describeError(err: unknown): Localized {
  if (isCommandError(err)) {
    return (t) => t.commandError(err);
  }
  const text = err instanceof Error ? err.message : String(err);
  return () => text;
}
