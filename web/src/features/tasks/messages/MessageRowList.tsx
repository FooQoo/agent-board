import { CircleHelpIcon, SendIcon, Trash2Icon } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { Message } from '@/shared/data/api/contracts';
import { Badge } from '@/shared/ui/badge';
import { Button } from '@/shared/ui/button';
import { formatDateTime } from '../../../shared/lib/time/formatTime';
import type { MessageKindTab } from './model/messages';
import { canSetAside } from './model/settled';
import { PlanBadge } from './PlanBadge';
import { SwipeTrash } from './SwipeTrash';
import type { SettledMessages } from './useSettledMessages';
import { RowButton } from '@/shared/ui/row-button';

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
function MessageRow({ message, onOpen }: { message: Message; onOpen: () => void }) {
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

/**
 * One item of the list. A message that is over, or an answer no AI has taken in, can be set aside:
 * on a phone by a swipe to the left (the tile of the summaries), on a PC by the trash button at
 * the right of the row. A question that waits for an answer and a request no agent accepted
 * cannot: they need an answer or a withdrawal first.
 */
function MessageItem({
  message,
  variant,
  revealed,
  onReveal,
  onOpen,
  onDismiss,
}: {
  message: Message;
  variant: 'dialog' | 'sheet';
  revealed: boolean;
  onReveal: (open: boolean) => void;
  onOpen: () => void;
  onDismiss?: () => void;
}) {
  const { t } = useTranslation();
  const label = t('messages.list.setAside', { id: message.id });
  if (!onDismiss) {
    return (
      <li className="message-item">
        <MessageRow message={message} onOpen={onOpen} />
      </li>
    );
  }
  if (variant === 'dialog') {
    return (
      <li className="message-item message-item--pc">
        <MessageRow message={message} onOpen={onOpen} />
        <Button
          type="button"
          variant="ghost"
          size="s"
          iconOnly
          className="message-item__trash"
          aria-label={label}
          title={label}
          onClick={onDismiss}
        >
          <Trash2Icon aria-hidden="true" />
        </Button>
      </li>
    );
  }
  return (
    <li className="message-item">
      <SwipeTrash
        revealed={revealed}
        onReveal={onReveal}
        onDismiss={onDismiss}
        label={label}
        bodyClassName="message-item__body"
      >
        {({ consumesClick }) => (
          <MessageRow
            message={message}
            onOpen={() => {
              if (consumesClick()) return;
              // An open row first closes the tile a swipe showed; a tap then opens the message.
              if (revealed) onReveal(false);
              else onOpen();
            }}
          />
        )}
      </SwipeTrash>
    </li>
  );
}

/** Newest first, whatever order the project lists them in. */
export function rowsOf(messages: readonly Message[], tab: MessageKindTab) {
  // What is open comes first and always shows; the finished messages follow, newest first.
  const open = (message: Message) => (message.turn === null ? 1 : 0);
  return messages
    .filter((message) => fromTab(message) === tab)
    .sort((a, b) => open(a) - open(b) || b.createdAt.localeCompare(a.createdAt));
}

const fromTab = (message: Message): MessageKindTab =>
  message.from === 'ai' ? 'fromAi' : 'fromYou';

/**
 * The rows of one tab: the open messages first, as before, then the latest finished ones with
 * "Show more" under them, which reads ten more at a time.
 */
export function Rows({
  rows,
  onOpen,
  variant,
  settled,
}: {
  rows: readonly Message[];
  onOpen: (message: Message) => void;
  variant: 'dialog' | 'sheet';
  /** The finished messages of this tab; without it the list shows what it is given and nothing more. */
  settled?: SettledMessages;
}) {
  const { t } = useTranslation();
  const [revealed, setRevealed] = useState<string | null>(null);
  if (rows.length === 0 && !settled?.more)
    return <p className="message-list__empty">{t('messages.list.empty')}</p>;
  return (
    <>
      {settled?.failed && (
        <p className="summary-error" role="alert">
          {t('messages.list.setAsideFailed')}
        </p>
      )}
      {settled?.loadFailed && (
        <p className="summary-error" role="alert">
          {t('messages.list.loadFailed')}
        </p>
      )}
      <ul
        className="message-list__rows"
        data-trash={(variant === 'dialog' && settled !== undefined) || undefined}
      >
        {rows.map((message) => (
          <MessageItem
            key={message.id}
            message={message}
            variant={variant}
            revealed={revealed === message.id}
            onReveal={(open) => setRevealed(open ? message.id : null)}
            onOpen={() => onOpen(message)}
            onDismiss={
              settled && canSetAside(message)
                ? () => {
                    setRevealed(null);
                    settled.dismiss(message.id);
                  }
                : undefined
            }
          />
        ))}
      </ul>
      {settled?.more && (
        <Button
          type="button"
          variant="outline"
          className="message-list__more"
          disabled={settled.loadingMore}
          onClick={settled.loadMore}
        >
          {t('messages.list.showMore')}
        </Button>
      )}
    </>
  );
}
