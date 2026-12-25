import type { KeyboardEvent, ReactNode } from 'react';
import { isImeKey } from '../shortcuts';

interface DialogProps {
  /** ダイアログの名前になる見出しの id */
  titleId: string;
  /** `dialog` に加えるクラス */
  className?: string;
  /** Escape キーで閉じる */
  onClose: () => void;
  children: ReactNode;
}

/** 背景を覆うモーダルダイアログ。Escape キーで閉じる */
export function Dialog({ titleId, className, onClose, children }: DialogProps) {
  const handleKeyDown = (event: KeyboardEvent) => {
    if (event.key === 'Escape' && !isImeKey(event.nativeEvent)) {
      onClose();
    }
  };

  return (
    <div className="dialog-backdrop">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        className={className ? `dialog ${className}` : 'dialog'}
        onKeyDown={handleKeyDown}
      >
        {children}
      </div>
    </div>
  );
}
