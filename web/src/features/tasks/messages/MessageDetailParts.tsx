import { ArrowLeftIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { WriteError } from '@/shared/api/writeErrors';
import { Badge } from '@/shared/ui/badge';
import { Button } from '@/shared/ui/button';
import { Spinner } from '@/shared/ui/spinner/Spinner';
import { type BrainstormRef, brainstormLabel, type NoteDelivery } from './model/messages';

/** How a failed write is told: a conflict (409) is the question changing under the person. */
export function failureKey(error: unknown): 'conflict' | 'gone' | 'failed' {
  if (error instanceof WriteError && error.status === 409) return 'conflict';
  if (error instanceof WriteError && error.status === 404) return 'gone';
  return 'failed';
}

export function DetailState({
  state,
  onReload,
}: {
  state: 'loading' | 'failed';
  onReload: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="message-detail__state" role={state === 'failed' ? 'alert' : undefined}>
      {state === 'failed' ? (
        <>
          <p>{t('messages.detail.loadFailed')}</p>
          <Button type="button" variant="outline" size="s" onClick={onReload}>
            {t('messages.detail.reload')}
          </Button>
        </>
      ) : (
        <Spinner size="lg" label={t('messages.detail.loading')} />
      )}
    </div>
  );
}

export function BackButton({ onBack }: { onBack: () => void }) {
  const { t } = useTranslation();
  return (
    <Button
      type="button"
      variant="outline"
      size="s"
      className="message-detail__back"
      onClick={onBack}
    >
      <ArrowLeftIcon aria-hidden="true" />
      {t('messages.detail.back')}
    </Button>
  );
}

/** The tasks an open message holds back. */
export function BlocksNote({ tasks }: { tasks: readonly number[] }) {
  const { t } = useTranslation();
  const ids = tasks.map((id) => `#${id}`).join(' ');
  return <p className="message-detail__blocks">{t('messages.detail.blocks', { tasks: ids })}</p>;
}

/** Which epic or task a brainstorm question is about, so each question names its target. */
export function BrainstormBadge({ target }: { target: BrainstormRef }) {
  const { t } = useTranslation();
  return (
    <p className="message-detail__brainstorm">
      <Badge variant="muted">
        {t('mode.brainstormBadge', { target: brainstormLabel(target) })}
      </Badge>
    </p>
  );
}

/** How far a note for a card has come; nothing while it is only stored. */
export function DeliveryNote({ delivery }: { delivery: NoteDelivery | null | undefined }) {
  const { t } = useTranslation();
  if (delivery !== 'delivered' && delivery !== 'acknowledged') return null;
  return <p className="message-detail__blocks">{t(`messages.detail.delivery.${delivery}`)}</p>;
}
