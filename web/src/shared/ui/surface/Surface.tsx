import { XIcon } from 'lucide-react';
import { type ReactNode, type Ref, useState } from 'react';
import { Dialog, DialogContent, DialogTitle } from '../dialog';
import { Drawer } from '../drawer';
import '../../styles/modal.css';
import './surface.css';

/**
 * A screen that opens above the board: a modal on the desktop, a bottom sheet on a phone. The body
 * scrolls, and the footer (the buttons) stays in view.
 */
export function Surface({
  kind,
  title,
  closeLabel,
  identity,
  badge,
  onClose,
  footer,
  className = '',
  dismissible = true,
  bodyRef,
  returnFocusTo,
  overlayClassName,
  initialFocusSelector = '.surface__body',
  children,
}: {
  kind: 'dialog' | 'sheet';
  title: string;
  /** The accessible name of the close button. */
  closeLabel: string;
  /** The small line above the title of a sheet. */
  identity?: ReactNode;
  /** A small label beside the title, such as the public preview badge. */
  badge?: ReactNode;
  onClose: () => void;
  footer?: ReactNode;
  className?: string;
  /** A sheet that cannot be dragged away while a save blocks closing. */
  dismissible?: boolean;
  /** The scrolling body, for a list that draws only the rows in view. */
  bodyRef?: Ref<HTMLDivElement>;
  /** Return focus to this element when the surface closes. */
  returnFocusTo?: () => HTMLElement | null;
  /** A class for the scrim of a dialog that opens over another dialog. */
  overlayClassName?: string;
  /** What takes the focus on open: the first match inside the surface (the body by default). */
  initialFocusSelector?: string;
  children: ReactNode;
}) {
  // Where the focus was when the dialog opened (the button that opened it).
  const [opener] = useState(() => document.activeElement);
  if (kind === 'sheet') {
    return (
      <Drawer
        open
        onOpenChange={(open) => !open && onClose()}
        identity={identity ?? ''}
        title={title}
        label={badge}
        closeLabel={closeLabel}
        className={`surface-sheet ${className}`.trim()}
        initialFocusSelector={initialFocusSelector}
        fitKeyboard
        dismissible={dismissible}
        returnFocusTo={returnFocusTo}
      >
        <div className="surface__body" tabIndex={-1} ref={bodyRef}>
          {children}
        </div>
        {footer && <div className="surface__footer">{footer}</div>}
      </Drawer>
    );
  }
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent
        className={`modal surface-modal ${className}`.trim()}
        showCloseButton={false}
        overlayClassName={overlayClassName}
        aria-describedby={undefined}
        onOpenAutoFocus={(event) => {
          // The dialog itself takes the focus, so no button shows a ring on open; a surface that
          // names a target (the checked radio, say) focuses that instead.
          event.preventDefault();
          if (!(event.currentTarget instanceof HTMLElement)) return;
          const target =
            initialFocusSelector === '.surface__body'
              ? null
              : event.currentTarget.querySelector<HTMLElement>(initialFocusSelector);
          (target ?? event.currentTarget).focus({ preventScroll: true });
          // A named target (the checked row of a long list) is scrolled into view inside its own scroller,
          // apart from the focus, so the page does not move under a sliding sheet.
          target?.scrollIntoView?.({ block: 'nearest' });
        }}
        onCloseAutoFocus={(event) => {
          // The dialog has no trigger of its own: focus goes back to the button that opened it.
          event.preventDefault();
          const target = returnFocusTo?.() ?? opener;
          if (target instanceof HTMLElement && target !== document.body && target.isConnected) {
            target.focus();
          }
        }}
      >
        <div className="modal__header">
          {badge ? (
            <div className="surface__heading">
              <DialogTitle className="modal__title">{title}</DialogTitle>
              {badge}
            </div>
          ) : (
            <DialogTitle className="modal__title">{title}</DialogTitle>
          )}
          <button type="button" className="modal__close" aria-label={closeLabel} onClick={onClose}>
            <XIcon aria-hidden="true" />
          </button>
        </div>
        <div className="surface__body" ref={bodyRef}>
          {children}
        </div>
        {footer && <div className="surface__footer">{footer}</div>}
      </DialogContent>
    </Dialog>
  );
}
