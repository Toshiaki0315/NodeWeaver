import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { isLanguage, messages, type Language, type Messages } from './messages';

/** 選んだ言語を次回起動時にも使うための保存キー */
export const LANGUAGE_STORAGE_KEY = 'nodeweaver.language';

interface I18n {
  language: Language;
  setLanguage: (language: Language) => void;
  t: Messages;
}

const I18nContext = createContext<I18n | null>(null);

function storedLanguage(): Language {
  const stored = localStorage.getItem(LANGUAGE_STORAGE_KEY);
  return isLanguage(stored) ? stored : 'ja';
}

interface I18nProviderProps {
  children: ReactNode;
  /** 指定すると保存済みの言語より優先する */
  initialLanguage?: Language;
}

/** 表示言語の状態と文言を提供する。既定は日本語で、選んだ言語は保存する */
export function I18nProvider({ children, initialLanguage }: I18nProviderProps) {
  const [language, setLanguageState] = useState<Language>(
    () => initialLanguage ?? storedLanguage(),
  );

  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  const value = useMemo<I18n>(
    () => ({
      language,
      setLanguage: (next) => {
        localStorage.setItem(LANGUAGE_STORAGE_KEY, next);
        setLanguageState(next);
      },
      t: messages[language],
    }),
    [language],
  );

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18n {
  const i18n = useContext(I18nContext);
  if (!i18n) {
    throw new Error('useI18n must be used inside I18nProvider');
  }
  return i18n;
}
