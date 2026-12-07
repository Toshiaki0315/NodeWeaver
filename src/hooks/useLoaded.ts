import { useEffect, useRef, useState } from 'react';
import { describeError, type Localized } from '../i18n/describeError';

/** 読み込んだ値、または失敗の理由 */
export type Loaded<T> = { value: T } | { error: Localized };

/**
 * `key` が変わるたびに `load` を呼び、その結果を返す。
 * `key` が null のときと、今の `key` の結果がまだ無いときは null（古い `key` の結果は捨てる）
 */
export function useLoaded<T>(key: string | null, load: () => Promise<T>): Loaded<T> | null {
  const [result, setResult] = useState<{ key: string; loaded: Loaded<T> } | null>(null);
  const loadRef = useRef(load);
  loadRef.current = load;

  useEffect(() => {
    if (key === null) {
      return;
    }
    let current = true;
    loadRef.current().then(
      (value) => {
        if (current) {
          setResult({ key, loaded: { value } });
        }
      },
      (err: unknown) => {
        if (current) {
          setResult({ key, loaded: { error: describeError(err) } });
        }
      },
    );
    return () => {
      current = false;
    };
  }, [key]);

  return key !== null && result?.key === key ? result.loaded : null;
}
