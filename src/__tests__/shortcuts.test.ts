import { describe, it, expect } from 'vitest';
import { isTextInput, shortcutAction } from '../shortcuts';

function press(key: string, options: KeyboardEventInit = {}, target: Element = document.body) {
  const event = new KeyboardEvent('keydown', { key, bubbles: true, ...options });
  Object.defineProperty(event, 'target', { value: target });
  return shortcutAction(event);
}

describe('shortcuts', () => {
  it('maps the menu shortcuts outside text fields', () => {
    expect(press('s', { metaKey: true })).toBe('save');
    expect(press('S', { metaKey: true, shiftKey: true })).toBe('saveAs');
    expect(press('z', { ctrlKey: true })).toBe('undo');
    expect(press('z', { metaKey: true, shiftKey: true })).toBe('redo');
    expect(press('v', { metaKey: true })).toBe('pasteNodes');
    expect(press('d', { metaKey: true })).toBe('duplicate');
    expect(press('f', { metaKey: true })).toBe('search');
    expect(press('Delete')).toBe('remove');
    expect(press('Backspace')).toBe('remove');
    expect(press('x', { metaKey: true })).toBeNull();
    expect(press('a')).toBeNull();
  });

  it('leaves editing keys to text fields but still saves and searches', () => {
    const input = document.createElement('input');
    document.body.append(input);
    expect(isTextInput(input)).toBe(true);
    expect(isTextInput(document.body)).toBe(false);
    expect(isTextInput(null)).toBe(false);
    expect(press('z', { metaKey: true }, input)).toBeNull();
    expect(press('Backspace', {}, input)).toBeNull();
    expect(press('s', { metaKey: true }, input)).toBe('save');
    expect(press('f', { metaKey: true }, input)).toBe('search');
    input.remove();
  });

  it('copies nodes only when no text on the page is selected', () => {
    expect(press('c', { metaKey: true })).toBe('copyNodes');
    const text = document.createElement('p');
    text.textContent = 'selected';
    document.body.append(text);
    window.getSelection()?.selectAllChildren(text);
    expect(press('c', { metaKey: true })).toBeNull();
    window.getSelection()?.removeAllRanges();
    text.remove();
  });
});
