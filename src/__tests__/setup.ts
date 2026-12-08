import '@testing-library/jest-dom/vitest';
import { afterEach } from 'vitest';

/**
 * Node 25 以降は組み込みの localStorage（保存先ファイル未指定では使えない）が jsdom のものを隠すため、
 * 使えない場合はメモリ上の Storage に置き換える
 */
class MemoryStorage implements Storage {
  private items = new Map<string, string>();
  get length() {
    return this.items.size;
  }
  clear() {
    this.items.clear();
  }
  getItem(key: string) {
    return this.items.get(key) ?? null;
  }
  key(index: number) {
    return [...this.items.keys()][index] ?? null;
  }
  removeItem(key: string) {
    this.items.delete(key);
  }
  setItem(key: string, value: string) {
    this.items.set(key, String(value));
  }
}

if (typeof globalThis.localStorage?.getItem !== 'function') {
  Object.defineProperty(globalThis, 'localStorage', {
    value: new MemoryStorage(),
    configurable: true,
  });
}

/** jsdom は要素のスクロールを実装していないので、何もしない関数を置く */
Element.prototype.scrollIntoView ??= function scrollIntoView() {};

afterEach(() => {
  localStorage.clear();
});
