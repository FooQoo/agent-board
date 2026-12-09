import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { IconLabel } from '@/shared/ui/icon-label';
import { keepFocusOnPress } from '@/shared/ui/keepFocus';

/**
 * The pinned buttons of an opened message: "Back" to the list on a phone, or "Later", and "Send
 * answer" while a question takes a written answer (an approval request is decided in its body).
 */
export function MessageFooter({
  back,
  sendable,
  canSend,
  busy,
  onLater,
  onSend,
}: {
  /** Goes back to the list; null when the message was not opened from it. */
  back: (() => void) | null;
  /** The question takes a written answer, so the footer has the send button. */
  sendable: boolean;
  /** The answer can be sent now. */
  canSend: boolean;
  busy: boolean;
  onLater: () => void;
  onSend: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="message-bar">
      {back ? (
        <Button type="button" variant="outline" disabled={busy} onClick={back}>
          {t('messages.detail.back')}
        </Button>
      ) : (
        <Button type="button" variant="outline" onClick={onLater}>
          {t('messages.detail.later')}
        </Button>
      )}
      {sendable && (
        <Button
          type="button"
          busy={busy}
          disabled={!canSend}
          onClick={onSend}
          {...keepFocusOnPress}
        >
          <IconLabel busy={busy}>{t('messages.detail.send')}</IconLabel>
        </Button>
      )}
    </div>
  );
}
