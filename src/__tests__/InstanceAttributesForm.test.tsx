import { screen, fireEvent } from '@testing-library/react';
import { describe, it, expect, vi } from 'vitest';
import { renderInEnglish, renderInJapanese } from './i18n';
import { EventNotifierForm, ExecutableForm } from '../components/InstanceAttributesForm';

describe('EventNotifierForm', () => {
  function renderForm(eventNotifier: number) {
    const onUpdate = vi.fn();
    renderInEnglish(<EventNotifierForm eventNotifier={eventNotifier} onUpdate={onUpdate} />);
    return onUpdate;
  }

  it('shows the bits of the EventNotifier', () => {
    renderForm(5);
    expect(screen.getByRole('heading', { name: 'EventNotifier' })).toBeInTheDocument();
    expect(screen.getByLabelText('SubscribeToEvents')).toBeChecked();
    expect(screen.getByLabelText('HistoryRead')).toBeChecked();
    expect(screen.getByLabelText('HistoryWrite')).not.toBeChecked();
    expect(screen.getByRole('button', { name: 'Apply' })).toBeDisabled();
  });

  it('sets the chosen bits and keeps the other bits', () => {
    // 16 は標準で意味の無いビット
    const onUpdate = renderForm(16);
    fireEvent.click(screen.getByLabelText('SubscribeToEvents'));
    fireEvent.click(screen.getByLabelText('HistoryWrite'));
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
    expect(onUpdate).toHaveBeenCalledWith(25);
  });

  it('does not submit an unchanged EventNotifier', () => {
    const onUpdate = renderForm(1);
    fireEvent.click(screen.getByLabelText('SubscribeToEvents'));
    fireEvent.click(screen.getByLabelText('SubscribeToEvents'));
    fireEvent.submit(screen.getByRole('form', { name: 'EventNotifier' }));
    expect(onUpdate).not.toHaveBeenCalled();
  });

  it('shows its button in Japanese', () => {
    renderInJapanese(<EventNotifierForm eventNotifier={0} onUpdate={vi.fn()} />);
    expect(screen.getByRole('button', { name: '適用' })).toBeDisabled();
  });
});

describe('ExecutableForm', () => {
  it('changes whether the method is executable', () => {
    const onUpdate = vi.fn();
    renderInEnglish(<ExecutableForm executable onUpdate={onUpdate} />);
    expect(screen.getByLabelText('Executable')).toBeChecked();
    fireEvent.submit(screen.getByRole('form', { name: 'Method attributes' }));
    expect(onUpdate).not.toHaveBeenCalled();
    fireEvent.click(screen.getByLabelText('Executable'));
    fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
    expect(onUpdate).toHaveBeenCalledWith(false);
  });

  it('shows its heading in Japanese', () => {
    renderInJapanese(<ExecutableForm executable={false} onUpdate={vi.fn()} />);
    expect(screen.getByRole('form', { name: 'Method の属性' })).toBeInTheDocument();
    expect(screen.getByLabelText('Executable')).not.toBeChecked();
  });
});
