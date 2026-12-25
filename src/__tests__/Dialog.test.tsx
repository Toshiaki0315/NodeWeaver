import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { Dialog } from '../components/Dialog';

describe('Dialog', () => {
  it('is a modal dialog named by its title, over a backdrop', () => {
    render(
      <Dialog titleId="t" className="export-dialog" onClose={vi.fn()}>
        <h2 id="t">Export</h2>
        <button type="button">OK</button>
      </Dialog>,
    );
    const dialog = screen.getByRole('dialog', { name: 'Export' });
    expect(dialog).toHaveAttribute('aria-modal', 'true');
    expect(dialog).toHaveClass('dialog', 'export-dialog');
    expect(dialog.parentElement).toHaveClass('dialog-backdrop');
    expect(screen.getByRole('button', { name: 'OK' })).toBeInTheDocument();
  });

  it('has only the dialog class when it is given no other', () => {
    render(
      <Dialog titleId="t" onClose={vi.fn()}>
        <h2 id="t">New</h2>
      </Dialog>,
    );
    expect(screen.getByRole('dialog', { name: 'New' })).toHaveAttribute('class', 'dialog');
  });

  it('closes when Escape is pressed inside it, and only then', () => {
    const onClose = vi.fn();
    render(
      <Dialog titleId="t" onClose={onClose}>
        <h2 id="t">Help</h2>
        <input aria-label="Name" />
      </Dialog>,
    );
    const input = screen.getByRole('textbox', { name: 'Name' });
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(onClose).not.toHaveBeenCalled();
    fireEvent.keyDown(input, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('stays open when Escape cancels an IME conversion', () => {
    const onClose = vi.fn();
    render(
      <Dialog titleId="t" onClose={onClose}>
        <h2 id="t">Help</h2>
        <input aria-label="Name" />
      </Dialog>,
    );
    const input = screen.getByRole('textbox', { name: 'Name' });
    fireEvent.keyDown(input, { key: 'Escape', isComposing: true });
    // WKWebView は変換を終えるキーを isComposing なしの keyCode 229 で送る
    fireEvent.keyDown(input, { key: 'Escape', keyCode: 229 });
    expect(onClose).not.toHaveBeenCalled();
  });
});
