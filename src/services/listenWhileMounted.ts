/**
 * Tauri のイベントの監視を登録し、解除する関数を返す（useEffect の後始末に使う）。
 * 登録が終わる前に解除されたら、登録が終わったところで解除する。
 * Tauri 外（ブラウザでの表示確認など）では登録できないが、画面はそのまま使える
 */
export function listenWhileMounted(registration: Promise<() => void>): () => void {
  let disposed = false;
  let unlisten: (() => void) | undefined;
  registration.then(
    (stop) => {
      if (disposed) {
        stop();
      } else {
        unlisten = stop;
      }
    },
    () => {},
  );
  return () => {
    disposed = true;
    unlisten?.();
  };
}
