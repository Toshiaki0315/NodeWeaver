import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, it, expect } from 'vitest';
import { I18nProvider, LANGUAGE_STORAGE_KEY, useI18n } from '../i18n/I18nProvider';

function Probe() {
  const { language, setLanguage, t } = useI18n();
  return (
    <button type="button" onClick={() => setLanguage(language === 'ja' ? 'en' : 'ja')}>
      {t.menuItems.save}
    </button>
  );
}

describe('I18nProvider', () => {
  afterEach(() => {
    localStorage.clear();
    document.documentElement.lang = '';
  });

  it('uses Japanese by default', () => {
    render(
      <I18nProvider>
        <Probe />
      </I18nProvider>,
    );
    expect(screen.getByRole('button')).toHaveTextContent('保存');
    expect(document.documentElement.lang).toBe('ja');
  });

  it('starts with the language chosen last time', () => {
    localStorage.setItem(LANGUAGE_STORAGE_KEY, 'en');
    render(
      <I18nProvider>
        <Probe />
      </I18nProvider>,
    );
    expect(screen.getByRole('button')).toHaveTextContent('Save');
  });

  it('ignores an unknown stored language', () => {
    localStorage.setItem(LANGUAGE_STORAGE_KEY, 'fr');
    render(
      <I18nProvider>
        <Probe />
      </I18nProvider>,
    );
    expect(screen.getByRole('button')).toHaveTextContent('保存');
  });

  it('switches language and remembers the choice', () => {
    render(
      <I18nProvider>
        <Probe />
      </I18nProvider>,
    );
    fireEvent.click(screen.getByRole('button'));

    expect(screen.getByRole('button')).toHaveTextContent('Save');
    expect(localStorage.getItem(LANGUAGE_STORAGE_KEY)).toBe('en');
    expect(document.documentElement.lang).toBe('en');
  });

  it('can start in a given language', () => {
    localStorage.setItem(LANGUAGE_STORAGE_KEY, 'ja');
    render(
      <I18nProvider initialLanguage="en">
        <Probe />
      </I18nProvider>,
    );
    expect(screen.getByRole('button')).toHaveTextContent('Save');
  });

  it('must be used inside the provider', () => {
    expect(() => render(<Probe />)).toThrow('useI18n must be used inside I18nProvider');
  });
});
