import { fireEvent, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { HelpDialog } from '../components/HelpDialog';
import { messages } from '../i18n/messages';
import { renderInEnglish, renderInJapanese } from './i18n';

describe('HelpDialog', () => {
  it('explains each part of the app and lists the keyboard shortcuts', () => {
    renderInEnglish(<HelpDialog onClose={vi.fn()} onOpenSample={vi.fn()} />);
    const dialog = screen.getByRole('dialog', { name: 'NodeWeaver Help' });
    for (const section of messages.en.helpSections) {
      expect(within(dialog).getByRole('heading', { name: section.heading })).toBeInTheDocument();
      for (const item of section.items) {
        expect(within(dialog).getByText(item)).toBeInTheDocument();
      }
    }
    const table = within(dialog).getByRole('table', { name: 'Keyboard shortcuts' });
    const rows = within(table).getAllByRole('row');
    expect(rows).toHaveLength(messages.en.helpShortcuts.length + 1);
    expect(within(rows[1]).getByText('⌘S')).toBeInTheDocument();
    expect(within(rows[1]).getByText('Save')).toBeInTheDocument();
  });

  it('says that ⇧⌘/ opens the Help menu, which macOS handles before the app', () => {
    renderInEnglish(<HelpDialog onClose={vi.fn()} onOpenSample={vi.fn()} />);
    const row = screen.getByText('⇧⌘/').closest('tr') as HTMLElement;
    expect(
      within(row).getByText('Open the Help menu, then choose NodeWeaver Help'),
    ).toBeInTheDocument();
  });

  it('says the same about ⇧⌘/ in Japanese', () => {
    renderInJapanese(<HelpDialog onClose={vi.fn()} onOpenSample={vi.fn()} />);
    const row = screen.getByText('⇧⌘/').closest('tr') as HTMLElement;
    expect(
      within(row).getByText('ヘルプメニューを開く（「NodeWeaver ヘルプ」を選ぶ）'),
    ).toBeInTheDocument();
  });

  it('opens the sample NodeSet and closes with the button or Escape', () => {
    const onClose = vi.fn();
    const onOpenSample = vi.fn();
    renderInEnglish(<HelpDialog onClose={onClose} onOpenSample={onOpenSample} />);
    const close = screen.getByRole('button', { name: 'Close' });
    expect(close).toHaveFocus();

    fireEvent.click(screen.getByRole('button', { name: 'Open sample NodeSet' }));
    expect(onOpenSample).toHaveBeenCalledTimes(1);
    fireEvent.click(close);
    fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });
    fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Enter' });
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('focuses the close button without scrolling to the end of the guide', () => {
    const focus = vi.spyOn(HTMLElement.prototype, 'focus');
    renderInEnglish(<HelpDialog onClose={vi.fn()} onOpenSample={vi.fn()} />);
    expect(focus).toHaveBeenCalledWith({ preventScroll: true });
    expect(focus.mock.contexts[0]).toBe(screen.getByRole('button', { name: 'Close' }));
    focus.mockRestore();
  });

  it('is written in Japanese too', () => {
    renderInJapanese(<HelpDialog onClose={vi.fn()} onOpenSample={vi.fn()} />);
    expect(screen.getByRole('dialog', { name: 'NodeWeaver ヘルプ' })).toBeInTheDocument();
    expect(screen.getByRole('table', { name: 'キーボードショートカット' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'サンプル NodeSet を開く' })).toBeInTheDocument();
    expect(messages.ja.helpSections).toHaveLength(messages.en.helpSections.length);
    expect(messages.ja.helpShortcuts.map((s) => s.keys)).toEqual(
      messages.en.helpShortcuts.map((s) => s.keys),
    );
    messages.ja.helpSections.forEach((section, i) => {
      expect(section.items).toHaveLength(messages.en.helpSections[i].items.length);
    });
  });
});
