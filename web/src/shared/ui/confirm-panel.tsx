import type { LucideIcon } from 'lucide-react';
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { Button } from '@/shared/ui/button';
import { DialogActions } from '@/shared/ui/dialog-actions';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';
import { cn } from '@/shared/lib/classnames/utils';
import { Surface } from './surface/Surface';
import '../styles/confirm-panel.css';

const CANCEL_SELECTOR = '[data-confirm-cancel]';

export interface ConfirmPanelProps {
  /**
   * Where the question shows: `inline` inside the panel it belongs to (a danger-bordered box), or
   * above the board, as a modal `dialog` on the PC or a bottom `sheet` on a phone.
   */
  kind?: 'inline' | 'dialog' | 'sheet';
  /** The question. Inline it is the box's text; above the board it is the description under the title. */
  message: ReactNode;
  /** Inline, a bold line above the message; above the board, the heading (required there). */
  title?: ReactNode;
  /** More of the question under the message, such as the list of the cards it touches. */
  children?: ReactNode;
  /** The reason the last attempt failed, if it did. */
  error?: ReactNode;
  /** A quiet line under the error, above the buttons (dialog and sheet only). */
  note?: ReactNode;
  confirmLabel: string;
  /** Shown beside `confirmLabel`, and swapped for the shared spinner while `busy`. */
  confirmIcon?: LucideIcon;
  /** `destructive` for a step that removes something; `default` for one that only moves it. */
  confirmVariant?: 'destructive' | 'default';
  /** The confirm button waits for something more, such as a check that the warning was read. */
  confirmDisabled?: boolean;
  /** Replaces the confirm label while `busy`, instead of the spinner. */
  busyLabel?: string;
  cancelLabel: string;
  busy: boolean;
  /** Keyboard focus goes to Cancel, the safe choice, when the inline panel opens. Above the board it always does. */
  focusOnMount?: boolean;
  className?: string;
  messageClassName?: string;
  /** The close button's name of a dialog or sheet; a dialog without it has no close button and ignores a press outside. */
  closeLabel?: string;
  /** Where the focus goes after a dialog closes when the button that opened it is gone. */
  fallbackFocus?: () => HTMLElement | null;
  onConfirm: () => void;
  onCancel: () => void;
}

/**
 * The question asked before a step that cannot be taken back or that needs a second look (start out
 * of order, send, archive, delete). The wording, the busy and failed states, and the confirm and
 * cancel buttons are the same wherever it shows; `kind` picks the frame.
 */
export function ConfirmPanel(props: ConfirmPanelProps) {
  return props.kind === 'dialog' || props.kind === 'sheet' ? (
    <ConfirmSurface {...props} kind={props.kind} />
  ) : (
    <ConfirmInline {...props} />
  );
}

function ConfirmButton({
  confirmLabel,
  confirmIcon: ConfirmIcon,
  confirmVariant = 'destructive',
  confirmDisabled = false,
  busyLabel,
  busy,
  onConfirm,
}: ConfirmPanelProps) {
  if (busyLabel !== undefined)
    return (
      <Button
        type="button"
        variant={confirmVariant}
        disabled={confirmDisabled || busy}
        onClick={onConfirm}
      >
        {busy ? busyLabel : confirmLabel}
      </Button>
    );
  return (
    <Button
      type="button"
      variant={confirmVariant}
      busy={busy}
      disabled={confirmDisabled || undefined}
      onClick={onConfirm}
    >
      {busy ? (
        <SpinnerIcon size="inherit" />
      ) : ConfirmIcon ? (
        <ConfirmIcon aria-hidden="true" />
      ) : null}
      {confirmLabel}
    </Button>
  );
}

function ConfirmInline(props: ConfirmPanelProps) {
  const {
    message,
    title,
    error,
    cancelLabel,
    busy,
    focusOnMount = false,
    className,
    messageClassName,
    onCancel,
  } = props;
  const messageId = useId();
  const cancelRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (focusOnMount) cancelRef.current?.focus();
  }, [focusOnMount]);
  return (
    <div className={cn('confirm-panel', className)} role="group" aria-labelledby={messageId}>
      <p id={messageId} className={cn('confirm-panel__message', messageClassName)}>
        {title && <strong className="confirm-panel__title">{title}</strong>}
        {message}
      </p>
      {error && (
        <p className="confirm-panel__error" role="alert">
          {error}
        </p>
      )}
      <DialogActions size="s" align="start">
        <ConfirmButton {...props} />
        <Button ref={cancelRef} type="button" variant="outline" disabled={busy} onClick={onCancel}>
          {cancelLabel}
        </Button>
      </DialogActions>
    </div>
  );
}

function ConfirmSurface(props: ConfirmPanelProps & { kind: 'dialog' | 'sheet' }) {
  const {
    kind,
    message,
    title,
    children,
    error,
    note,
    cancelLabel,
    busy,
    className,
    messageClassName,
    closeLabel,
    fallbackFocus,
    onCancel,
  } = props;
  // The button that opened the question, where the focus goes back to.
  const [opener] = useState(() =>
    document.activeElement instanceof HTMLElement ? document.activeElement : null,
  );
  const strict = closeLabel === undefined;
  return (
    <Surface
      kind={kind}
      title={typeof title === 'string' ? title : ''}
      closeLabel={closeLabel ?? ''}
      closeButton={!strict}
      closeOnOutside={!strict}
      busy={busy}
      description={kind === 'dialog' && strict ? message : undefined}
      descriptionClassName={messageClassName}
      onClose={() => !busy && onCancel()}
      requestClose={(after) => {
        if (busy) return;
        onCancel();
        after();
      }}
      dismissible={!busy}
      initialFocusSelector={strict ? CANCEL_SELECTOR : undefined}
      returnFocusTo={
        fallbackFocus
          ? () => (opener?.isConnected && !opener.matches(':disabled') ? opener : fallbackFocus())
          : undefined
      }
      className={cn(strict && 'confirm-dialog', className)}
      footer={
        <>
          {error && (
            <p className="confirm-dialog__error" role="alert">
              {error}
            </p>
          )}
          {note && <p className="confirm-dialog__note">{note}</p>}
          <DialogActions>
            <Button
              type="button"
              variant="outline"
              disabled={busy}
              onClick={onCancel}
              data-confirm-cancel=""
            >
              {cancelLabel}
            </Button>
            <ConfirmButton {...props} />
          </DialogActions>
        </>
      }
    >
      {!(kind === 'dialog' && strict) && message}
      {children}
    </Surface>
  );
}
