import { Trash2Icon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { Message } from '@/shared/data/api/contracts';
import { ConfirmPanel } from '@/shared/ui/confirm-panel';
import { requestRemoval } from './model/settled';

/**
 * The question under a request whose trash was pressed: what removing it does in its state (an open
 * request is withdrawn, a plan that is going on is stopped, and the cards it made stay). A failure
 * stays on the panel, and Remove tries again.
 */
export function RemoveRequestConfirm({
  message,
  busy,
  failed,
  onConfirm,
  onCancel,
}: {
  message: Message;
  busy: boolean;
  failed: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  return (
    <ConfirmPanel
      className="message-item__confirm"
      title={t('messages.list.removeRequest.title', { id: message.id })}
      message={t(`messages.list.removeRequest.${requestRemoval(message)}`)}
      error={failed ? t('messages.list.removeRequest.failed', { id: message.id }) : undefined}
      confirmLabel={t('messages.list.removeRequest.confirm')}
      confirmIcon={Trash2Icon}
      cancelLabel={t('messages.list.removeRequest.cancel')}
      busy={busy}
      focusOnMount
      onConfirm={onConfirm}
      onCancel={onCancel}
    />
  );
}
