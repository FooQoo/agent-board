// Shared exclusive modal and drawer switching rule for both PC dialogs and phone drawers.
//
// Only one top-level modal or drawer stays open at a time. Opening a new one closes the previous
// one (through its unsaved-input / saving guard when it has one), hands off the board focus target
// across the switch, and never automatically reopens the previous screen when the new one closes.

export interface ModalEntry {
  /** Unique token for one open modal or drawer instance. */
  id: symbol;
  /**
   * Attempts to close this modal or drawer so another can take over (or to return to the board).
   * - Clean and idle: closes at once and invokes `after()`.
   * - Saving: refuses the switch and does not invoke `after()`.
   * - Dirty (unsaved input): asks before discarding and invokes `after()` only on discard.
   */
  requestClose: (after: () => void) => void;
  /** Optional operable element on the board to restore focus to when returning to the board. */
  getBoardFocus?: () => HTMLElement | null;
}

let active: ModalEntry | null = null;
/** Operable element on the board that held focus before the current modal session began. */
let sessionReturnFocus: HTMLElement | null = null;
/** True while `switchModal` is closing the previous modal so a replacement can take over. */
let switching = false;
let clearFocusTimer: ReturnType<typeof setTimeout> | null = null;

function cancelClearFocus(): void {
  if (clearFocusTimer !== null) {
    clearTimeout(clearFocusTimer);
    clearFocusTimer = null;
  }
}

/** Whether `element` is an operable element on the board (outside any open modal or drawer). */
function isBoardFocusable(
  element: Element | null | undefined,
  allowInert = false,
): element is HTMLElement {
  if (!(element instanceof HTMLElement)) return false;
  if (element === document.body || element === document.documentElement) return false;
  if (!element.isConnected) return false;
  if (element.closest('[role="dialog"], [role="alertdialog"]')) return false;
  if (!allowInert && element.closest('[inert], [hidden], [aria-hidden="true"]')) return false;
  if (element.matches(':disabled') || element.getAttribute('aria-disabled') === 'true') {
    return false;
  }
  const style = window.getComputedStyle(element);
  if (style.display === 'none' || style.visibility === 'hidden') return false;
  return true;
}

/** Captures the current board focus target if none is recorded yet for this modal session. */
function captureBoardFocus(preferred?: HTMLElement | null): void {
  if (isBoardFocusable(preferred, true)) {
    sessionReturnFocus = preferred;
    return;
  }
  if (isBoardFocusable(sessionReturnFocus, true)) return;
  if (isBoardFocusable(document.activeElement, true)) {
    sessionReturnFocus = document.activeElement;
  }
}

/** Finds an operable element on the board when the original opener is no longer available. */
export function findBoardFocusTarget(): HTMLElement | null {
  const selectors = [
    '[data-phone-nav-bar] button[data-selected="true"]:not(:disabled)',
    '[data-phone-nav-bar] button:not(:disabled)',
    'header button:not(:disabled)',
    'main button:not(:disabled)',
    'main [tabindex="0"]',
    'button:not(:disabled)',
  ];
  for (const selector of selectors) {
    for (const candidate of document.querySelectorAll<HTMLElement>(selector)) {
      if (isBoardFocusable(candidate)) return candidate;
    }
  }
  return null;
}

/** Whether a top-level modal or drawer currently holds the exclusive slot. */
export function hasActiveModal(): boolean {
  return active !== null;
}

/** Whether a switch between two modals is currently in progress. */
export function isSwitchingModal(): boolean {
  return switching;
}

/** Whether a closing modal should return focus to the board (no replacement modal is active). */
export function shouldRestoreBoardFocus(): boolean {
  return active === null && !switching && !document.querySelector('[role="dialog"]');
}

/**
 * Restores keyboard focus to an operable element on the board when returning from the last modal.
 * Does nothing while another modal is open or taking over.
 */
export function restoreBoardFocus(preferred?: HTMLElement | null): void {
  if (!shouldRestoreBoardFocus()) return;
  cancelClearFocus();
  const target = isBoardFocusable(preferred, true)
    ? preferred
    : isBoardFocusable(sessionReturnFocus, true)
      ? sessionReturnFocus
      : findBoardFocusTarget();
  sessionReturnFocus = null;
  target?.focus();
}

/**
 * Claims the exclusive modal slot for `entry`. If a different top-level modal is already active,
 * that previous modal is asked to close immediately so only `entry` stays open.
 */
export function claimModal(entry: ModalEntry): void {
  cancelClearFocus();
  const previous = active;
  if (previous?.id === entry.id) {
    active = entry;
    const preferred = entry.getBoardFocus?.() ?? null;
    if (isBoardFocusable(preferred)) sessionReturnFocus = preferred;
    return;
  }
  // Keep the board focus target from the start of the session across modal switches.
  captureBoardFocus(previous?.getBoardFocus?.() ?? entry.getBoardFocus?.() ?? null);
  const entryFocus = entry.getBoardFocus?.() ?? null;
  if (previous === null && isBoardFocusable(entryFocus)) {
    sessionReturnFocus = entryFocus;
  }
  active = entry;
  switching = false;
  if (previous !== null) {
    previous.requestClose(() => {});
  }
}

/** Updates callbacks for an already active modal entry without re-triggering switch logic. */
export function updateModal(entry: ModalEntry): void {
  if (active?.id === entry.id) {
    active = entry;
  }
}

/**
 * Releases the exclusive modal slot when a modal closes or unmounts.
 * Keeps `sessionReturnFocus` across the current microtask so a replacement modal mounting in the
 * same commit inherits it; clears it afterward if no replacement claimed the slot.
 */
export function releaseModal(id: symbol): void {
  if (active?.id !== id) return;
  const handedOff = active.getBoardFocus?.() ?? null;
  if (isBoardFocusable(handedOff)) sessionReturnFocus = handedOff;
  active = null;
  // Keep `sessionReturnFocus` long enough for a replacement modal to claim the slot or for Radix
  // FocusScope's deferred `onCloseAutoFocus` cleanup to restore focus to the board.
  cancelClearFocus();
  clearFocusTimer = setTimeout(() => {
    clearFocusTimer = null;
    if (active === null && !switching) {
      sessionReturnFocus = null;
    }
  }, 100);
}

/**
 * Requests a switch from whatever modal is currently open (if any) to `openNext`.
 * Runs the active modal's close guard first (preserving unsaved input and saving protection),
 * then invokes `openNext` once the previous modal has agreed to close.
 */
export function switchModal(openNext: () => void): void {
  cancelClearFocus();
  const current = active;
  if (current === null) {
    captureBoardFocus();
    openNext();
    return;
  }
  captureBoardFocus(current.getBoardFocus?.() ?? null);
  switching = true;
  try {
    current.requestClose(() => {
      // If `requestClose` closed synchronously, release `current` before `openNext` mounts so
      // `claimModal` does not call `current.requestClose` a second time.
      if (active?.id === current.id) active = null;
      openNext();
    });
  } finally {
    queueMicrotask(() => {
      switching = false;
    });
  }
}

/**
 * Closes whatever top-level modal is currently open (respecting its unsaved-input / saving guard),
 * and optionally runs `after` once it has closed.
 */
export function closeActiveModal(after?: () => void): void {
  const current = active;
  if (current === null) {
    after?.();
    return;
  }
  current.requestClose(() => {
    if (active?.id === current.id) active = null;
    after?.();
  });
}

/** Resets module state between isolated unit tests. */
export function resetModalSwitch(): void {
  cancelClearFocus();
  active = null;
  sessionReturnFocus = null;
  switching = false;
}
