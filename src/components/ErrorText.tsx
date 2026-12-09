interface ErrorTextProps {
  /** 知らせるエラー。空なら何も表示しない */
  message: string | undefined;
  /** `error-text` に加えるクラス */
  className?: string;
}

/** 操作の失敗を知らせる一文（スクリーンリーダーにも alert として伝える） */
export function ErrorText({ message, className }: ErrorTextProps) {
  if (!message) {
    return null;
  }
  return (
    <p role="alert" className={className ? `error-text ${className}` : 'error-text'}>
      {message}
    </p>
  );
}
