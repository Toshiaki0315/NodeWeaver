import { screen, fireEvent } from '@testing-library/react';
import { renderInEnglish, renderInJapanese } from './i18n';
import { describe, it, expect, vi } from 'vitest';
import { NewNodeSetDialog } from '../components/NewNodeSetDialog';

function renderDialog(error?: string) {
  const handlers = { onCreate: vi.fn(), onCancel: vi.fn() };
  renderInEnglish(<NewNodeSetDialog error={error} {...handlers} />);
  return handlers;
}

describe('NewNodeSetDialog', () => {
  it('asks for a namespace URI and focuses it', () => {
    renderDialog();
    const dialog = screen.getByRole('dialog', { name: 'New NodeSet' });
    expect(dialog).toHaveAttribute('aria-modal', 'true');
    const input = screen.getByLabelText('Namespace URI');
    expect(input).toHaveValue('');
    expect(input).toHaveFocus();
    expect(input).toHaveAttribute('placeholder', 'http://example.com/UA/MyModel/');
    expect(screen.getByRole('button', { name: 'Create' })).toBeDisabled();
  });

  it('creates with the trimmed namespace URI', () => {
    const { onCreate } = renderDialog();
    fireEvent.change(screen.getByLabelText('Namespace URI'), {
      target: { value: ' urn:example:boiler ' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create' }));
    expect(onCreate).toHaveBeenCalledWith('urn:example:boiler');
  });

  it('does not create without a namespace URI', () => {
    const { onCreate } = renderDialog();
    fireEvent.change(screen.getByLabelText('Namespace URI'), { target: { value: '  ' } });
    fireEvent.submit(screen.getByRole('form', { name: 'New NodeSet' }));
    expect(onCreate).not.toHaveBeenCalled();
  });

  it('cancels with the button or the Escape key', () => {
    const { onCancel } = renderDialog();
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    fireEvent.keyDown(screen.getByLabelText('Namespace URI'), { key: 'Escape' });
    fireEvent.keyDown(screen.getByLabelText('Namespace URI'), { key: 'Enter' });
    expect(onCancel).toHaveBeenCalledTimes(2);
  });

  it('shows why creation failed', () => {
    renderDialog('The namespace URI is empty');
    expect(screen.getByRole('alert')).toHaveTextContent('The namespace URI is empty');
  });

  it('shows its labels in Japanese', () => {
    renderInJapanese(<NewNodeSetDialog onCreate={vi.fn()} onCancel={vi.fn()} />);
    expect(screen.getByRole('dialog', { name: '新しい NodeSet' })).toBeInTheDocument();
    expect(screen.getByLabelText('名前空間 URI')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '作成' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'キャンセル' })).toBeInTheDocument();
    expect(screen.queryByRole('alert')).toBeNull();
  });
});
