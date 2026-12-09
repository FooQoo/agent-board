import { CircleAlertIcon } from 'lucide-react';
import { useRef, useState, type FormEvent, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Badge } from '@/shared/ui/badge';
import { Button, CloseButton } from '@/shared/ui/button';
import { IconLabel } from '@/shared/ui/icon-label';
import { DialogActions } from '@/shared/ui/dialog-actions';
import { Dialog, DialogContent, DialogTitle } from '@/shared/ui/dialog';
import { restoreBoardFocus } from '../../lib/modals/modalSwitch';
import { useExclusiveModal } from '../../lib/modals/useExclusiveModal';
import { isTouchScreen } from '../../lib/viewport/isTouchScreen';
import { findTaskButton } from '../dialog-frame/DialogFrame';
import { DiscardConfirm } from './DiscardConfirm';
import { useSaveShortcut } from './useSaveShortcut';
import '../../styles/editor.css';
import './editor-common.css';
import '../../styles/rich-table.css';
import '../../styles/rich-body.css';

export interface EditorShellProps {
  /** `#14` — shown before the title when the dialog is about an existing card. */
  taskId?: number;
  /** Shown before the title instead of `#taskId`, for an epic (its EPIC-ID). */
  idLabel?: string;
  /** The label the focus returns to when the dialog closes, if the opener is gone. */
  returnFocusSelector?: string;
  title: ReactNode;
  /** Shown after the title: a label such as Draft, or a badge element; empty shows nothing. */
  badge: ReactNode;
  /** There are unsaved changes: closing asks first. */
  dirty: boolean;
  saving: boolean;
  /** The save failed: the band above the footer says so and offers Retry. */
  error: string | null;
  onRetry?: () => void;
  /** The text is over the limit: the band above the footer says how much to remove. */
  overLimit?: { message: string; count: string } | null;
  /** The dialog is done: saved, or closed. */
  onClose: () => void;
  /** The line at the left of the footer: text, or an `EditorStatus` for lines with icons. */
  status?: ReactNode;
  /** The box at the left of the footer, before the status (the draft box of a card or an epic). */
  footerStart?: ReactNode;
  /** The buttons at the right of the footer, after Cancel (and before the submit button). */
  actions?: ReactNode;
  /**
   * The name of the footer's submit button, for a dialog that saves. The footer is then a form:
   * the button and Cmd+S or Ctrl+S both submit it, and the submit runs `onSave`. While `saving`
   * the button keeps its name and shows the shared spinner.
   */
  submitLabel?: string;
  /** The submit button waits for something more, such as a change or a valid title. */
  submitDisabled?: boolean;
  /** A line between the status and the buttons (a count of what the buttons act on). */
  footerEnd?: ReactNode;
  /** False leaves Cancel out of the footer, for a dialog that closes only from its header. */
  footerClose?: boolean;
  /** The footer form's submit and Cmd+S or Ctrl+S run this. It checks for itself whether a save can start. */
  onSave?: () => void;
  /** Extra class on the dialog, for a screen that restyles the shell (the docs dialog). */
  className?: string;
  /** Data attributes on the dialog, for the same purpose as `className`. */
  dialogData?: Record<`data-${string}`, string | undefined>;
  /** The label of the footer button that closes the dialog; Cancel unless the dialog only reads. */
  closeLabel?: string;
  /** What gets the focus when the dialog opens; the first text input unless a dialog says otherwise. */
  initialFocusSelector?: string;
  /** The footer line while saving; "Saving…" unless a dialog keeps its own line. */
  savingStatus?: ReactNode;
  /** True while an outer confirmation dialog replaces the editor so only one dialog is shown. */
  confirmOpen?: boolean;
  children: ReactNode;
}

/**
 * The large dialog of the editor: header, body, the error and over-limit bands above the footer,
 * and the footer with its buttons, plus the discard question.
 */
export function EditorShell({
  taskId,
  idLabel,
  returnFocusSelector,
  title,
  badge,
  dirty,
  saving,
  error,
  onRetry,
  overLimit = null,
  onClose,
  status,
  footerStart,
  actions,
  submitLabel,
  submitDisabled = false,
  footerEnd,
  footerClose = true,
  onSave,
  className,
  dialogData,
  closeLabel,
  initialFocusSelector = 'input',
  savingStatus,
  confirmOpen = false,
  children,
}: EditorShellProps) {
  const { t } = useTranslation();
  const [asking, setAsking] = useState(false);
  const afterClose = useRef<(() => void) | null>(null);
  const footerForm = useRef<HTMLFormElement>(null);
  // Where the focus was when the dialog opened (the button that opened it).
  const [opener] = useState(() => document.activeElement);
  const submits = submitLabel !== undefined && onSave !== undefined;
  // A dialog that saves has a form for a footer. Without a submit it stays a plain row; the props
  // only a form uses are then left undefined.
  const Footer = (submits ? 'form' : 'div') as 'form';
  // The shortcut submits the footer form, so it takes the same path as the button.
  useSaveShortcut(
    onSave &&
      (() => {
        const form = footerForm.current;
        if (submits && form !== null) form.requestSubmit();
        else onSave();
      }),
  );

  const preferredBoardFocus = (): HTMLElement | null => {
    if (opener instanceof HTMLElement && opener !== document.body && opener.isConnected) {
      return opener;
    }
    if (returnFocusSelector !== undefined) {
      return document.querySelector<HTMLElement>(returnFocusSelector);
    }
    if (taskId !== undefined) {
      return findTaskButton(taskId);
    }
    return null;
  };

  const requestClose = (after?: () => void) => {
    if (saving) return;
    afterClose.current = after ?? null;
    if (dirty) {
      setAsking(true);
      return;
    }
    onClose();
    after?.();
  };

  useExclusiveModal(true, {
    requestClose: (after) => requestClose(after),
    getBoardFocus: preferredBoardFocus,
  });

  const shownId = idLabel ?? (taskId !== undefined ? `#${taskId}` : undefined);

  return (
    <>
      {!asking && !confirmOpen && (
        <Dialog open onOpenChange={(open) => !open && requestClose()}>
          <DialogContent
            className={`editor-dialog editor-dialog--edit${className ? ` ${className}` : ''}`}
            {...dialogData}
            showCloseButton={false}
            aria-describedby={undefined}
            // A click on the backdrop must not throw away what was typed into a new card; for an
            // existing draft it goes through the same unsaved-changes question as Cancel.
            // While an enlarged picture is open, Escape closes only that picture, not the dialog.
            onEscapeKeyDown={(event) => {
              const close = document.querySelector<HTMLElement>('[data-lightbox] .lightbox__close');
              if (close === null) return;
              event.preventDefault();
              close.click();
            }}
            onOpenAutoFocus={(event) => {
              event.preventDefault();
              if (!(event.currentTarget instanceof HTMLElement)) return;
              // On a touch screen the focus stays on the dialog, so the keyboard does not cover it.
              const target = isTouchScreen()
                ? event.currentTarget
                : event.currentTarget.querySelector<HTMLElement>(initialFocusSelector);
              target?.focus({ preventScroll: true });
            }}
            onCloseAutoFocus={(event) => {
              event.preventDefault();
              restoreBoardFocus(preferredBoardFocus());
            }}
          >
            <div className="editor__header">
              <DialogTitle className="editor__heading">
                {shownId !== undefined && <span className="editor__id">{shownId}</span>}
                <span className="editor__title">{title}</span>
                <span className="editor__badge">
                  {typeof badge === 'string' && badge !== '' ? (
                    <Badge variant="accent">{badge}</Badge>
                  ) : (
                    badge
                  )}
                </span>
              </DialogTitle>
              <CloseButton
                className="editor__close"
                aria-label={t('dialog.close')}
                disabled={saving}
                onClick={() => requestClose()}
              />
            </div>
            {children}
            {error !== null && (
              <div className="editor__error" role="alert">
                <CircleAlertIcon aria-hidden="true" />
                <span className="editor__error-text">{error}</span>
                {onRetry && (
                  <Button
                    type="button"
                    variant="outline"
                    size="s"
                    className="editor__retry"
                    disabled={saving}
                    onClick={onRetry}
                  >
                    {t('editor.retry')}
                  </Button>
                )}
              </div>
            )}
            {overLimit !== null && (
              <div className="editor__limit" role="status">
                <CircleAlertIcon aria-hidden="true" />
                <span className="editor__limit-text">{overLimit.message}</span>
                <span className="editor__limit-count">{overLimit.count}</span>
              </div>
            )}
            <Footer
              ref={submits ? footerForm : undefined}
              className="editor__footer"
              data-saving={saving ? 'true' : undefined}
              onSubmit={
                submits
                  ? (event: FormEvent) => {
                      event.preventDefault();
                      onSave?.();
                    }
                  : undefined
              }
              noValidate={submits || undefined}
            >
              {footerStart}
              <span className="editor__status" role="status">
                {saving ? (savingStatus ?? t('editor.savingStatus')) : status}
              </span>
              {footerEnd}
              <DialogActions>
                {footerClose && (
                  <Button
                    type="button"
                    variant="outline"
                    disabled={saving}
                    onClick={() => requestClose()}
                  >
                    {closeLabel ?? t('dialog.cancel')}
                  </Button>
                )}
                {actions}
                {submits && (
                  <Button type="submit" busy={saving} disabled={submitDisabled}>
                    <IconLabel busy={saving}>{submitLabel}</IconLabel>
                  </Button>
                )}
              </DialogActions>
            </Footer>
          </DialogContent>
        </Dialog>
      )}
      <DiscardConfirm
        open={asking}
        onOpenChange={(next) => {
          if (!next) afterClose.current = null;
          setAsking(next);
        }}
        onKeep={() => {
          afterClose.current = null;
          setAsking(false);
        }}
        onDiscard={() => {
          setAsking(false);
          onClose();
          const next = afterClose.current;
          afterClose.current = null;
          next?.();
        }}
      />
    </>
  );
}
