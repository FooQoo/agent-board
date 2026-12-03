import { type ReactNode, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { Dialog as DialogPrimitive } from 'radix-ui';
import { restoreBoardFocus } from '../lib/modals/modalSwitch';
import { useExclusiveModal } from '../lib/modals/useExclusiveModal';
import { useDrawerDrag } from './use-drawer-drag';
import { isTouchScreen } from '../lib/viewport/isTouchScreen';
import { CloseButton } from './button';
import { RowButton } from './row-button';
import './drawer.css';

/**
 * A bottom sheet on the shared Radix Dialog: modal, closed by Escape, the backdrop or the close
 * button. Dragging the top area (handle and header, but not the close button) down moves the sheet and dismisses it past a threshold; the drag is
 * painted outside React (see `useDrawerDrag`).
 */
export function Drawer({
  open,
  onOpenChange,
  identity,
  title,
  label,
  aside,
  closeLabel,
  dismissLabel,
  initialFocusSelector,
  className,
  fitKeyboard = false,
  dismissible = true,
  exclusive = true,
  restoreToBoard,
  requestClose,
  returnFocusTo,
  children,
}: {
  open: boolean;
  onOpenChange(open: boolean): void;
  identity: ReactNode;
  title: string;
  label?: ReactNode;
  /** Shown at the right end of the first row, beside the identity (a status chip, the assignee). */
  aside?: ReactNode;
  /** The close button's name; the details wording unless a sheet gives its own. */
  closeLabel?: string;
  /** The handle's name, for the swipe-down dismiss. */
  dismissLabel?: string;
  /** What gets the focus when the sheet opens; the handle unless a sheet says otherwise. */
  initialFocusSelector?: string;
  /** Extra class on the sheet, for a sheet that sets its own height. */
  className?: string;
  /** Sizes the sheet to the visible area while the on-screen keyboard is open (see drawer.css). */
  fitKeyboard?: boolean;
  /** False while a save blocks closing: the swipe-down drag is off, so the sheet is never left pulled down. */
  dismissible?: boolean;
  /** Whether this drawer participates in the shared exclusive switching rule. */
  exclusive?: boolean;
  /** Whether closing restores focus through the board fallback (defaults to `exclusive`). */
  restoreToBoard?: boolean;
  /** Custom close handler used when another drawer replaces this one. */
  requestClose?: (after: () => void) => void;
  /** Where the focus goes when the sheet closes, instead of what had it when the sheet opened. */
  returnFocusTo?: () => HTMLElement | null;
  children: ReactNode;
}) {
  const { t } = useTranslation();
  const popup = useRef<HTMLDivElement>(null);
  const overlay = useRef<HTMLDivElement>(null);
  const handle = useDrawerDrag({ open, onOpenChange, popup, overlay, dismissible });
  // Focus goes back where it was when the sheet opened; the sheet has no trigger of its own.
  const returnFocus = useRef<HTMLElement | null>(null);
  const wasOpen = useRef(false);
  if (open && !wasOpen.current) {
    returnFocus.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
  }
  wasOpen.current = open;
  useExclusiveModal(exclusive && open, {
    onClose: () => onOpenChange(false),
    requestClose,
    getBoardFocus: () => returnFocusTo?.() ?? returnFocus.current,
  });
  const useBoardRestore = restoreToBoard ?? exclusive;

  return (
    <DialogPrimitive.Root open={open} onOpenChange={onOpenChange}>
      <DialogPrimitive.Portal>
        <DialogPrimitive.Overlay
          ref={overlay}
          className="mobile-drawer__overlay"
          data-slot="drawer-backdrop"
        />
        <DialogPrimitive.Content
          ref={popup}
          className={['mobile-drawer', fitKeyboard && 'mobile-drawer--fit-keyboard', className]
            .filter(Boolean)
            .join(' ')}
          data-slot="drawer-popup"
          data-swipe-direction="down"
          aria-describedby={undefined}
          onInteractOutside={(event) => {
            // The phone's bottom bar and transient notices stay in front of the sheet: a tap on
            // either runs its own handler and must not dismiss the sheet underneath.
            if (
              event.target instanceof Element &&
              event.target.closest('[data-phone-nav-bar], [data-transient-notice]')
            ) {
              event.preventDefault();
            }
          }}
          onOpenAutoFocus={(event) => {
            const target =
              initialFocusSelector === undefined
                ? null
                : event.currentTarget instanceof HTMLElement
                  ? event.currentTarget.querySelector<HTMLElement>(initialFocusSelector)
                  : null;
            if (target === null) {
              // The sheet itself takes the focus, not the handle (the first control, which Radix would pick):
              // WebKit matches :focus-visible for a focus() no key or tap came before, such as a notification
              // opening the sheet, and the handle would then show a ring on open.
              event.preventDefault();
              if (event.currentTarget instanceof HTMLElement) {
                event.currentTarget.focus({ preventScroll: true });
              }
              return;
            }
            event.preventDefault();
            // On a touch screen a text field is not focused on open: it would raise the keyboard
            // over the sheet before the question is read. The sheet itself takes focus instead.
            if (
              isTouchScreen() &&
              target.matches('input, textarea') &&
              event.currentTarget instanceof HTMLElement
            ) {
              event.currentTarget.focus({ preventScroll: true });
              return;
            }
            target.focus({ preventScroll: true });
          }}
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            const target = returnFocusTo?.() ?? returnFocus.current;
            returnFocus.current = null;
            if (useBoardRestore) restoreBoardFocus(target);
            else target?.focus();
          }}
        >
          <div className="mobile-drawer__content" data-slot="drawer-content">
            <div className="mobile-drawer__top" {...handle}>
              <RowButton
                type="button"
                className="mobile-drawer__handle"
                aria-label={dismissLabel ?? t('monitor.drawer.dismiss')}
                onKeyDown={(event) => {
                  if (event.key === 'ArrowDown') {
                    event.preventDefault();
                    onOpenChange(false);
                  }
                }}
              >
                <span className="mobile-drawer__handle-indicator" aria-hidden="true" />
              </RowButton>
              <header className="mobile-drawer__header">
                <div className="mobile-drawer__heading">
                  {aside ? (
                    <div className="mobile-drawer__first-row">
                      <p className="mobile-drawer__identity">{identity}</p>
                      <div className="mobile-drawer__aside">{aside}</div>
                    </div>
                  ) : (
                    <p className="mobile-drawer__identity">{identity}</p>
                  )}
                  <DialogPrimitive.Title className="mobile-drawer__title">
                    {title}
                  </DialogPrimitive.Title>
                  {label}
                </div>
                <DialogPrimitive.Close asChild>
                  <CloseButton
                    className="mobile-drawer__close"
                    aria-label={closeLabel ?? t('detail.close')}
                  />
                </DialogPrimitive.Close>
              </header>
            </div>
            {children}
          </div>
        </DialogPrimitive.Content>
      </DialogPrimitive.Portal>
    </DialogPrimitive.Root>
  );
}
