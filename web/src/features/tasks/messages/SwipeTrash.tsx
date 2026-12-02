import { Trash2Icon } from 'lucide-react';
import { type CSSProperties, type ReactNode, useRef } from 'react';
import {
  actionsWidth,
  type RevealSide,
  revealOffset,
  revealProgress,
} from '@/shared/lib/gesture/cardReveal';
import { useCardGesture } from '@/shared/lib/gesture/useCardGesture';
import { RowButton } from '@/shared/ui/row-button';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';
import '@/shared/styles/swipe-card.css';

/**
 * A row of the Messages list that a left swipe takes to a trash tile: the board card's own swipe
 * (`useCardGesture` slides the row left, and the tile grows from a dot, drawn with the
 * `swipe-card__*` styles). A tap that ends a swipe is not a click: the content gets
 * `consumesClick` to ask. A rightward move is always left to the tab swipe.
 *
 * Without `hold` the gesture is always armed, so a leftward move that starts on the row belongs
 * to the row: the summaries on a phone. With `hold` the row works as a board card does: a hold
 * chooses it (a focus ring shows), and only then does a leftward swipe open the trash; before that
 * a sideways move is the tab swipe's. Removable questions and requests use it, on the PC and on
 * the phone.
 */
export function SwipeTrash({
  revealed,
  onReveal,
  onDismiss,
  label,
  bodyClassName,
  busy = false,
  hold,
  itemKey,
  children,
}: {
  revealed: boolean;
  onReveal: (open: boolean) => void;
  onDismiss: () => void;
  /** The accessible name of the trash tile. */
  label: string;
  /** The class of the sliding body, for the row's own look. */
  bodyClassName: string;
  /** The row's dismissal is waiting for a response: show a spinner on the trash tile and block repeat taps. */
  busy?: boolean;
  /** The row is chosen by a hold first, like a board card; the parent owns which row is chosen. */
  hold?: { armed: boolean; onArm: () => void };
  /** Names the row's element (`data-swipe-card`), so a press outside the chosen row lets it go. */
  itemKey?: string;
  children: (gesture: { consumesClick: () => boolean }) => ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const side: RevealSide | null = revealed ? 'right' : null;
  const rightWidth = actionsWidth(1);
  const { drag, consumesClick, handlers } = useCardGesture(ref, {
    revealed: side,
    onRevealChange: (next) => onReveal(next === 'right'),
    armed: hold?.armed ?? true,
    onArm: hold?.onArm ?? (() => {}),
    leftWidth: 0,
    rightWidth,
    disabled: busy,
    // A swipe to the right belongs to the tab swipe; only a swipe to the left opens the trash.
    swipeRight: false,
  });
  const offset = drag ?? revealOffset(side, 0, rightWidth);
  return (
    <div
      ref={ref}
      className="swipe-card"
      data-swipe-card={itemKey}
      data-armed={hold?.armed || undefined}
      data-dragging={drag !== null || undefined}
      {...handlers}
    >
      <div
        className="swipe-card__actions"
        data-side="right"
        data-revealed={offset < 0 || undefined}
        style={
          {
            width: `${offset < 0 ? Math.min(rightWidth, Math.abs(offset)) : 0}px`,
            '--reveal': offset < 0 ? revealProgress(offset, rightWidth) : 0,
          } as CSSProperties
        }
      >
        <RowButton
          type="button"
          data-swipe-action
          data-busy={busy ? '' : undefined}
          className="swipe-card__tile swipe-card__tile--archive"
          tabIndex={revealed ? 0 : -1}
          aria-hidden={!revealed}
          aria-label={label}
          aria-busy={busy || undefined}
          disabled={busy}
          onClick={onDismiss}
        >
          {busy ? <SpinnerIcon size="inherit" /> : <Trash2Icon aria-hidden="true" />}
        </RowButton>
      </div>
      <div
        className={`swipe-card__body ${bodyClassName}`}
        style={offset !== 0 ? { transform: `translateX(${offset}px)` } : undefined}
      >
        {children({ consumesClick })}
      </div>
    </div>
  );
}
