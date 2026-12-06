import { render, type RenderOptions } from '@testing-library/react';
import type { ReactElement, ReactNode } from 'react';
import { I18nProvider } from '../i18n/I18nProvider';
import type { Language } from '../i18n/messages';

function wrapperFor(language: Language) {
  return function Wrapper({ children }: { children: ReactNode }) {
    return <I18nProvider initialLanguage={language}>{children}</I18nProvider>;
  };
}

/** 英語表示で描画する（rerender しても言語は保たれる） */
export function renderInEnglish(ui: ReactElement, options?: RenderOptions) {
  return render(ui, { wrapper: wrapperFor('en'), ...options });
}

/** 日本語表示で描画する */
export function renderInJapanese(ui: ReactElement, options?: RenderOptions) {
  return render(ui, { wrapper: wrapperFor('ja'), ...options });
}
