import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  claimModal,
  closeActiveModal,
  hasActiveModal,
  releaseModal,
  resetModalSwitch,
  restoreBoardFocus,
  shouldRestoreBoardFocus,
  switchModal,
} from './modalSwitch';

afterEach(() => {
  resetModalSwitch();
  document.body.innerHTML = '';
});

describe('modalSwitch', () => {
  it('closes the previous modal when a new modal claims the slot', () => {
    const firstClose = vi.fn();
    const secondClose = vi.fn();
    const firstId = Symbol('first');
    const secondId = Symbol('second');

    claimModal({
      id: firstId,
      requestClose: (done) => {
        firstClose();
        done();
      },
    });
    expect(hasActiveModal()).toBe(true);

    claimModal({
      id: secondId,
      requestClose: (done) => {
        secondClose();
        done();
      },
    });
    expect(firstClose).toHaveBeenCalledTimes(1);
    expect(secondClose).not.toHaveBeenCalled();

    // Releasing the replaced first modal does not clear the active second modal.
    releaseModal(firstId);
    expect(hasActiveModal()).toBe(true);
    expect(shouldRestoreBoardFocus()).toBe(false);

    releaseModal(secondId);
    expect(hasActiveModal()).toBe(false);
    expect(shouldRestoreBoardFocus()).toBe(true);
  });

  it('runs a dirty modal close guard before switching and only opens the next modal on discard', () => {
    const callbacks: Array<() => void> = [];
    const closed = vi.fn();
    const openedNext = vi.fn();
    const firstId = Symbol('dirty');

    claimModal({
      id: firstId,
      requestClose: (done) => {
        callbacks.push(done);
      },
    });

    switchModal(openedNext);
    expect(openedNext).not.toHaveBeenCalled();
    expect(callbacks).toHaveLength(1);

    // User chooses discard: the dirty modal closes and the next modal opens.
    closed();
    callbacks[0]?.();
    expect(openedNext).toHaveBeenCalledTimes(1);
  });

  it('hands off board focus across a modal switch and restores it when returning to the board', () => {
    const boardButton = document.createElement('button');
    boardButton.textContent = 'Menu';
    document.body.append(boardButton);
    boardButton.focus();

    const firstId = Symbol('settings');
    const secondId = Symbol('theme');

    claimModal({
      id: firstId,
      requestClose: (done) => done(),
      getBoardFocus: () => boardButton,
    });

    // Simulate switching to a second modal whose opener was inside the closed first modal.
    switchModal(() => {
      releaseModal(firstId);
      claimModal({
        id: secondId,
        requestClose: (done) => done(),
      });
    });

    // While the second modal is open, restoring focus does nothing.
    const otherButton = document.createElement('button');
    otherButton.textContent = 'Other';
    document.body.append(otherButton);
    otherButton.focus();
    restoreBoardFocus();
    expect(document.activeElement).toBe(otherButton);

    // Closing the second modal restores focus to the board button from the start of the session.
    releaseModal(secondId);
    restoreBoardFocus();
    expect(document.activeElement).toBe(boardButton);
  });

  it('falls back to an operable board element when the original opener was removed', () => {
    const transientOpener = document.createElement('button');
    const boardFallback = document.createElement('button');
    boardFallback.textContent = 'Header button';
    document.body.append(transientOpener, boardFallback);
    transientOpener.focus();

    const id = Symbol('runlog');
    claimModal({ id, requestClose: (done) => done() });
    transientOpener.remove();

    releaseModal(id);
    restoreBoardFocus(transientOpener);
    expect(document.activeElement).toBe(boardFallback);
  });

  it('closes the active modal through closeActiveModal', () => {
    const onClose = vi.fn();
    const after = vi.fn();
    claimModal({
      id: Symbol('log'),
      requestClose: (done) => {
        onClose();
        done();
      },
    });

    closeActiveModal(after);
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(after).toHaveBeenCalledTimes(1);
    expect(hasActiveModal()).toBe(false);
  });
});
