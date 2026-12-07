import { useEffect, useId, useRef, type KeyboardEvent } from 'react';
import { useI18n } from '../i18n/I18nProvider';

interface HelpDialogProps {
  /** 同梱のサンプル NodeSet を開く */
  onOpenSample: () => void;
  onClose: () => void;
}

/** アプリ内のヘルプ（操作ガイドとキーボードショートカットの一覧） */
export function HelpDialog({ onOpenSample, onClose }: HelpDialogProps) {
  const id = useId();
  const { t } = useI18n();
  const closeButton = useRef<HTMLButtonElement>(null);

  // 閉じるボタンにフォーカスを移しても、ガイドは先頭から見せる（autoFocus だと末尾までスクロールする）
  useEffect(() => {
    closeButton.current?.focus({ preventScroll: true });
  }, []);

  const handleKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      onClose();
    }
  };

  return (
    <div className="dialog-backdrop">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={`${id}-title`}
        className="dialog help-dialog"
        onKeyDown={handleKeyDown}
      >
        <h2 id={`${id}-title`}>{t.helpTitle}</h2>
        <p className="dialog-help">{t.helpIntro}</p>
        {t.helpSections.map((section) => (
          <section key={section.heading}>
            <h3>{section.heading}</h3>
            <ul>
              {section.items.map((item) => (
                <li key={item}>{item}</li>
              ))}
            </ul>
          </section>
        ))}
        <section>
          <h3 id={`${id}-shortcuts`}>{t.helpShortcutsTitle}</h3>
          <table aria-labelledby={`${id}-shortcuts`} className="shortcut-table">
            <thead>
              <tr>
                <th scope="col">{t.helpShortcutKeys}</th>
                <th scope="col">{t.helpShortcutAction}</th>
              </tr>
            </thead>
            <tbody>
              {t.helpShortcuts.map((shortcut) => (
                <tr key={shortcut.keys}>
                  <td>
                    <kbd>{shortcut.keys}</kbd>
                  </td>
                  <td>{shortcut.action}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
        <div className="dialog-buttons">
          <button type="button" onClick={onOpenSample}>
            {t.openSample}
          </button>
          <button type="button" ref={closeButton} onClick={onClose}>
            {t.close}
          </button>
        </div>
      </div>
    </div>
  );
}
