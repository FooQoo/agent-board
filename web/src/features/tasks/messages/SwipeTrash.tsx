import { Trash2Icon } from 'lucide-react';
import type { ReactNode } from 'react';
import { SwipeRow } from '@/shared/ui/swipe-row/SwipeRow';

/**
 * A row of the Messages list that a left swipe takes to a trash tile: the shared swipe row with one
 * tile on the right. A tap that ends a swipe is not a click: the content gets `consumesClick` to
 * ask. A rightward move is always left to the tab swipe.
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
  return (
    <SwipeRow
      right={[
        {
          id: 'trash',
          label,
          icon: <Trash2Icon aria-hidden="true" />,
          danger: true,
          busy,
          onClick: onDismiss,
        },
      ]}
      revealed={revealed ? 'right' : null}
      onRevealChange={(next) => onReveal(next === 'right')}
      armed={hold?.armed}
      onArm={hold?.onArm}
      disabled={busy}
      // A swipe to the right belongs to the tab swipe; only a swipe to the left opens the trash.
      swipeRight={false}
      itemKey={itemKey}
      closeOnTap={false}
      bodyClassName={bodyClassName}
    >
      {children}
    </SwipeRow>
  );
}
