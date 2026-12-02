import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { DialogActions } from '@/shared/ui/dialog-actions';
import { Dialog, DialogContent, DialogTitle } from '@/shared/ui/dialog';
import { restoreBoardFocus } from '../../lib/modals/modalSwitch';
import { Surface } from '../surface/Surface';
import '../../styles/editor.css';

export interface DiscardConfirmProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Keeps the edit: the question closes and the dialog stays as it was. */
  onKeep: () => void;
  /** Throws the edit away and carries on (closing, or moving to another card). */
  onDiscard: () => void;
  keepLabel?: string;
  discardLabel?: string;
  /** A modal dialog on the PC board, or a bottom sheet on a phone. */
  kind?: 'dialog' | 'sheet';
}

/** The question asked before an unsaved edit is thrown away. Shared by the editors. */
export function DiscardConfirm({
  open,
  onOpenChange,
  onKeep,
  onDiscard,
  keepLabel,
  discardLabel,
  kind = 'dialog',
}: DiscardConfirmProps) {
  const { t } = useTranslation();
  const actions = (
    <DialogActions>
      <Button type="button" variant="outline" onClick={onKeep}>
        {keepLabel ?? t('editor.keepEditing')}
      </Button>
      <Button type="button" variant="destructive" onClick={onDiscard}>
        {discardLabel ?? t('editor.discard')}
      </Button>
    </DialogActions>
  );
  if (kind === 'sheet') {
    if (!open) return null;
    return (
      <Surface
        kind="sheet"
        exclusive={false}
        title={t('editor.discardTitle')}
        closeLabel={t('dialog.close')}
        onClose={() => onOpenChange(false)}
        className="editor-confirm"
        footer={actions}
      >
        <p className="editor-confirm__body" id="editor-confirm-body">
          {t('editor.discardBody')}
        </p>
      </Surface>
    );
  }
  // No exit animation (see .editor-confirm-overlay): the editor opens this question again as soon as it is
  // closed (Keep editing, then Escape).
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        className="editor-confirm"
        overlayClassName="editor-confirm-overlay"
        showCloseButton={false}
        aria-describedby="editor-confirm-body"
        onInteractOutside={(event) => {
          if (event.target instanceof Element && event.target.closest('[data-phone-nav-bar]')) {
            event.preventDefault();
          }
        }}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          restoreBoardFocus();
        }}
      >
        <DialogTitle className="editor-confirm__title">{t('editor.discardTitle')}</DialogTitle>
        <p className="editor-confirm__body" id="editor-confirm-body">
          {t('editor.discardBody')}
        </p>
        {actions}
      </DialogContent>
    </Dialog>
  );
}
