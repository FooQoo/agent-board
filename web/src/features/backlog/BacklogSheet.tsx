import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';
import { useDrawerDrag } from '@/shared/ui/use-drawer-drag';
import '../../shared/styles/backlog.css';
import { SELECTION_PARTS, type SelectionAction } from './selectionAction';
import { RowButton } from '@/shared/ui/row-button';

/** The longest the sheet's slide down takes, in ms; a sheet whose animation never reports its end is removed after it. */
const EXIT_FALLBACK_MS = 400;

/** The custom property that tells the lane how much of its foot the open sheet covers (px). */
const HEIGHT_VAR = '--backlog-sheet-height';

/**
 * The phone's selection mode as a short bottom drawer of its own: a handle and the two choices,
 * "Cancel" and "Send to Todo (N)". Unlike the detail and question sheets it is not modal: there is no
 * backdrop, a tap on the page behind does not close it, the focus is not trapped, and the cards stay
 * tappable and scrollable while it stands, so the person keeps picking. It closes only by Cancel,
 * Escape, a pull down on its handle, or once the cards were sent, and every close ends the mode.
 * It shares the sheet's look, slide animation and pull-down gesture (`useDrawerDrag`).
 */
export function BacklogSheet({
  action = 'send',
  open,
  count,
  busy,
  onCancel,
  onSend,
}: {
  /** `send`: the Backlog's send to Todo; `archive`: the Done lane's archive. */
  action?: SelectionAction;
  open: boolean;
  count: number;
  busy?: boolean;
  /** Any way of closing the sheet: the parent leaves the selection mode. */
  onCancel: () => void;
  onSend: () => void;
}) {
  const { t } = useTranslation();
  const parts = SELECTION_PARTS[action];
  const popup = useRef<HTMLElement>(null);
  const noBackdrop = useRef<HTMLElement>(null);
  const handle = useDrawerDrag({
    open,
    onOpenChange: (next) => !next && onCancel(),
    popup,
    overlay: noBackdrop,
    dismissible: !busy,
  });

  // The sheet stays mounted while it slides down.
  const [mounted, setMounted] = useState(open);
  if (open && !mounted) setMounted(true);
  useEffect(() => {
    if (open || !mounted) return;
    const timer = window.setTimeout(() => setMounted(false), EXIT_FALLBACK_MS);
    return () => window.clearTimeout(timer);
  }, [open, mounted]);

  // The lane keeps room under its last card for as tall as the sheet is.
  useEffect(() => {
    const node = popup.current;
    if (!mounted || !node) return;
    const root = document.documentElement;
    const write = () => root.style.setProperty(HEIGHT_VAR, `${node.offsetHeight}px`);
    write();
    const observer = new ResizeObserver(write);
    observer.observe(node);
    return () => {
      observer.disconnect();
      root.style.removeProperty(HEIGHT_VAR);
    };
  }, [mounted]);

  if (!mounted) return null;
  return (
    <section
      ref={popup}
      className="backlog-sheet"
      data-state={open ? 'open' : 'closed'}
      aria-label={t(parts.barLabel)}
      onAnimationEnd={(event) => {
        if (event.target === popup.current && !open) setMounted(false);
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape') onCancel();
      }}
    >
      <div className="backlog-sheet__top" {...handle}>
        <RowButton
          type="button"
          className="backlog-sheet__handle"
          aria-label={t('backlog.sheetDismiss')}
          onKeyDown={(event) => {
            if (event.key === 'ArrowDown') {
              event.preventDefault();
              onCancel();
            }
          }}
        >
          <span className="backlog-sheet__handle-indicator" aria-hidden="true" />
        </RowButton>
      </div>
      <div className="backlog-sheet__actions">
        <span className="sr-only" role="status">
          {t(parts.selected, { count })}
        </span>
        <Button type="button" variant="outline" disabled={busy} onClick={onCancel}>
          <span className="backlog-sheet__label">{t('backlog.cancel')}</span>
        </Button>
        <Button type="button" busy={busy} disabled={count === 0} onClick={onSend}>
          {busy ? <SpinnerIcon size="inherit" /> : <parts.Icon aria-hidden="true" />}
          <span className="backlog-sheet__label">{t(parts.submit, { count })}</span>
        </Button>
      </div>
    </section>
  );
}
