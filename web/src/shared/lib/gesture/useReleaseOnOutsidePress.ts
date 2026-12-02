import { useEffect, useRef } from 'react';

/**
 * Lets a chosen item go when a press starts anywhere outside it. An item is chosen by a hold
 * (`useCardGesture`): a board card or a message row in the Messages list. `selector` matches the
 * chosen item's element; while it is `null` nothing is chosen and nothing is listened to.
 */
export function useReleaseOnOutsidePress(selector: string | null, release: () => void) {
  const latest = useRef(release);
  latest.current = release;
  useEffect(() => {
    if (selector === null) return;
    const close = (event: PointerEvent) => {
      if (!(event.target as Element).closest(selector)) latest.current();
    };
    document.addEventListener('pointerdown', close, true);
    return () => document.removeEventListener('pointerdown', close, true);
  }, [selector]);
}
