import { useLayoutEffect, useRef } from 'react';
import { claimModal, releaseModal, updateModal } from './modalSwitch';

export interface ExclusiveModalOptions {
  /**
   * Attempts to close this modal or drawer so another can take over (or to return to the board).
   * When omitted, `onClose` is called directly and then `after()` runs.
   */
  requestClose?: (after: () => void) => void;
  /** Simple close handler for modals without unsaved-input confirmation or saving blocks. */
  onClose?: () => void;
  /** Optional board-level element to restore focus to when returning to the board. */
  getBoardFocus?: () => HTMLElement | null;
}

/**
 * Connects an open top-level modal or drawer to the shared exclusive switching rule.
 * When `active` is true, any previously open modal closes; when another modal opens later,
 * `requestClose` (or `onClose`) is invoked to close this one.
 */
export function useExclusiveModal(active: boolean, options: ExclusiveModalOptions): void {
  const idRef = useRef<symbol | null>(null);
  if (idRef.current === null) idRef.current = Symbol('exclusive-modal');
  const latest = useRef(options);
  latest.current = options;

  useLayoutEffect(() => {
    if (!active) return;
    const id = idRef.current as symbol;
    const entry = {
      id,
      requestClose: (after: () => void) => {
        if (latest.current.requestClose) {
          latest.current.requestClose(after);
        } else {
          latest.current.onClose?.();
          after();
        }
      },
      getBoardFocus: () => latest.current.getBoardFocus?.() ?? null,
    };
    claimModal(entry);
    return () => releaseModal(id);
  }, [active]);

  useLayoutEffect(() => {
    if (!active || idRef.current === null) return;
    const id = idRef.current;
    updateModal({
      id,
      requestClose: (after: () => void) => {
        if (latest.current.requestClose) {
          latest.current.requestClose(after);
        } else {
          latest.current.onClose?.();
          after();
        }
      },
      getBoardFocus: () => latest.current.getBoardFocus?.() ?? null,
    });
  });
}
