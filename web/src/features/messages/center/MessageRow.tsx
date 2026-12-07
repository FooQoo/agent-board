import { CircleHelpIcon, SendIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { Message } from '@/shared/data/api/contracts';
import { Badge } from '@/shared/ui/badge';
import { RowButton } from '@/shared/ui/row-button';
import { formatDateTime } from '../../../shared/lib/time/formatTime';
import { PlanBadge } from './PlanBadge';

const TYPE_ICONS = {
  question: CircleHelpIcon,
  request: SendIcon,
} as const;

/**
 * The state of a listed message: unanswered, waiting to be picked up, an answer waiting for an AI
 * to take it in, or over.
 */
function StateBadge({ message }: { message: Message }) {
  const { t } = useTranslation();
  // A request that names no card shows what its planning session is doing, not that it waits.
  if (message.plan) return <PlanBadge plan={message.plan} />;
  // A notice waits for nobody: it is marked, not counted as unanswered.
  if (message.notice) return <Badge variant="outline">{t('messages.type.notice')}</Badge>;
  if (message.turn === null) return <Badge variant="muted">{t('messages.state.settled')}</Badge>;
  if (message.turn === 'human')
    return <Badge variant="pending">{t('messages.state.unanswered')}</Badge>;
  return (
    <Badge variant="muted">
      {message.type === 'question'
        ? t('messages.state.answerWaitingPickup')
        : t('messages.state.waitingPickup')}
    </Badge>
  );
}

/** One row: the kind, the direction, its state and the first line. */
export function MessageRow({ message, onOpen }: { message: Message; onOpen: () => void }) {
  const { t } = useTranslation();
  const Icon = TYPE_ICONS[message.type];
  return (
    <RowButton
      type="button"
      className="message-row"
      data-type={message.type}
      disabled={onOpen === undefined}
      onClick={onOpen}
    >
      <span className="message-row__icon" aria-hidden="true">
        <Icon />
      </span>
      <span className="message-row__main">
        <span className="message-row__meta">
          <span>
            {t(message.notice ? 'messages.type.notice' : `messages.type.${message.type}`)}
          </span>
          <span>{message.to === 'human' ? t('messages.list.toYou') : t('messages.list.toAi')}</span>
          <span className="message-row__id">{message.id}</span>
          <span>{formatDateTime(message.createdAt)}</span>
          {message.notice && <span>{t('messages.state.noticeNote')}</span>}
        </span>
        <span className="message-row__title">{message.title}</span>
      </span>
      <StateBadge message={message} />
    </RowButton>
  );
}
