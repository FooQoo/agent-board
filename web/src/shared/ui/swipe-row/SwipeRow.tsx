import {
  type CSSProperties,
  type HTMLAttributes,
  type ReactNode,
  type Ref,
  type RefObject,
  useRef,
} from 'react';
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

/** One tile a swipe uncovers beside the row. */
export interface SwipeRowTile {
  /** Tells the tiles apart; also the tile's `data-target` when `target` is set. */
  id: string;
  /** The tile's accessible name. */
  label: string;
  icon: ReactNode;
  onClick: () => void;
  /** Names what the tile does (`data-target`), such as the lane a card moves to. */
  target?: string;
  /** A tile that removes the row: the danger color. */
  danger?: boolean;
  /** The tile's step is waiting for a response: a spinner shows, and the tile cannot be pressed again. */
  busy?: boolean;
  ref?: Ref<HTMLButtonElement>;
}

export interface SwipeRowProps {
  /** The row's own element, for a parent that focuses it or reads its key presses. */
  ref?: RefObject<HTMLDivElement | null>;
  /** Tiles a swipe to the right uncovers (on the left), and those a swipe to the left uncovers (on the right). */
  left?: readonly SwipeRowTile[];
  right?: readonly SwipeRowTile[];
  /** The side whose tiles are showing. The parent owns it, so it can close the row from outside. */
  revealed: RevealSide | null;
  onRevealChange: (revealed: RevealSide | null) => void;
  /**
   * The row is chosen by a hold first, as a board card is, and this says whether it is (a focus ring
   * shows). Without it, the row is always ready to slide.
   */
  armed?: boolean;
  onArm?: () => void;
  /** The row takes no gesture (it is off screen, or its step is running). */
  disabled?: boolean;
  /** Whether a rightward swipe slides the row (default true); off where it switches tabs instead. */
  swipeRight?: boolean;
  /** Names the row's element (`data-swipe-card`), so a press outside the chosen row lets it go. */
  itemKey?: string | number;
  /**
   * True (the default): the click that ends a swipe never reaches the content, and a tap on an open
   * row closes it. False: the content asks `consumesClick` itself, and handles its own taps.
   */
  closeOnTap?: boolean;
  /**
   * The row narrows on the side of its tiles instead of sliding, so all of its content stays in
   * view while they show. For rows whose tiles take much of the width, such as a board card's two.
   */
  narrows?: boolean;
  /** The class of the sliding body, for the row's own look. */
  bodyClassName?: string;
  /** More attributes of the row's element, such as the keyboard's way in. */
  rowProps?: HTMLAttributes<HTMLDivElement>;
  children: ReactNode | ((gesture: { consumesClick: () => boolean }) => ReactNode);
}

/**
 * A row that a finger slides sideways to uncover tiles beside it: a board card on the phone, an
 * archived task, a message. The row slides under the finger (`useCardGesture`), and each tile grows
 * from a dot as it comes into view (the `swipe-card__*` styles).
 */
export function SwipeRow({
  ref: rowRef,
  left = [],
  right = [],
  revealed,
  onRevealChange,
  armed,
  onArm,
  disabled,
  swipeRight,
  itemKey,
  closeOnTap = true,
  narrows,
  bodyClassName,
  rowProps,
  children,
}: SwipeRowProps) {
  const ownRef = useRef<HTMLDivElement>(null);
  const ref = rowRef ?? ownRef;
  const leftWidth = actionsWidth(left.length);
  const rightWidth = actionsWidth(right.length);
  const { drag, consumesClick, handlers } = useCardGesture(ref, {
    revealed,
    onRevealChange,
    armed: armed ?? true,
    onArm: onArm ?? (() => {}),
    leftWidth,
    rightWidth,
    disabled,
    swipeRight,
  });
  const offset = drag ?? revealOffset(revealed, leftWidth, rightWidth);
  // A narrowing row gives up the uncovered width on the tiles' side; a sliding one moves over it.
  const bodyStyle: CSSProperties | undefined =
    offset === 0
      ? undefined
      : narrows
        ? { width: `calc(100% - ${Math.abs(offset)}px)`, marginLeft: offset > 0 ? offset : 0 }
        : { transform: `translateX(${offset}px)` };

  const tile = (spec: SwipeRowTile, open: boolean) => (
    <RowButton
      key={spec.id}
      ref={spec.ref}
      type="button"
      data-swipe-action
      data-target={spec.target}
      data-busy={spec.busy ? '' : undefined}
      className={spec.danger ? 'swipe-card__tile swipe-card__tile--archive' : 'swipe-card__tile'}
      tabIndex={open ? 0 : -1}
      aria-hidden={!open}
      aria-label={spec.label}
      aria-busy={spec.busy || undefined}
      disabled={spec.busy || undefined}
      onClick={spec.onClick}
    >
      {spec.busy ? <SpinnerIcon size="inherit" /> : spec.icon}
    </RowButton>
  );

  const side = (name: RevealSide, tiles: readonly SwipeRowTile[], width: number, shown: boolean) =>
    tiles.length > 0 && (
      <div
        className="swipe-card__actions"
        data-side={name}
        data-revealed={shown || undefined}
        style={
          {
            width: `${shown ? Math.min(width, Math.abs(offset)) : 0}px`,
            '--reveal': shown ? revealProgress(offset, width) : 0,
          } as CSSProperties
        }
      >
        {tiles.map((spec) => tile(spec, revealed === name))}
      </div>
    );

  return (
    <div
      ref={ref}
      {...rowProps}
      className="swipe-card"
      data-swipe-card={itemKey}
      data-revealed={closeOnTap ? (revealed ?? undefined) : undefined}
      data-armed={armed || undefined}
      data-dragging={drag !== null || undefined}
      {...handlers}
      onClickCapture={
        closeOnTap
          ? (event) => {
              // The click that ends a swipe is not a tap; a tap on an open row closes it.
              if ((event.target as Element).closest('[data-swipe-action]')) return;
              if (consumesClick() || revealed !== null) {
                event.preventDefault();
                event.stopPropagation();
                if (revealed !== null && !consumesClick()) onRevealChange(null);
              }
            }
          : undefined
      }
    >
      {side('left', left, leftWidth, offset > 0)}
      {side('right', right, rightWidth, offset < 0)}
      <div
        className={bodyClassName ? `swipe-card__body ${bodyClassName}` : 'swipe-card__body'}
        data-narrows={narrows || undefined}
        style={bodyStyle}
      >
        {typeof children === 'function' ? children({ consumesClick }) : children}
      </div>
    </div>
  );
}
