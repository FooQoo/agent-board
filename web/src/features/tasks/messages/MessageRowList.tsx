import { CircleHelpIcon, SendIcon, Trash2Icon } from 'lucide-react';
import { type RefObject, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { Message } from '@/shared/data/api/contracts';
import { Badge } from '@/shared/ui/badge';
import { Button } from '@/shared/ui/button';
import { formatDateTime } from '../../../shared/lib/time/formatTime';
import { ArchiveListFooter, type ListFooterLabels } from '../archive/ArchiveListFooter';
import { useLoadMoreOnSight } from '../model/useLoadMoreAtEnd';
import type { MessageKindTab } from './model/messages';
import { canSetAside } from './model/settled';
import { useReleaseOnOutsidePress } from '@/shared/lib/gesture/useReleaseOnOutsidePress';
import { PlanBadge } from './PlanBadge';
import { RemoveRequestConfirm } from './RemoveRequestConfirm';
import { RequestItem, requestKey } from './RequestItem';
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

/**
 * One question of the list. A question that is over, or an answer no AI has taken in, can be set
 * aside: on a phone by a swipe to the left (the tile of the summaries), on a PC by the trash button
 * at the right of the row. A question that waits for an answer cannot: it needs an answer first.
 * The requests are `RequestItem`s.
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
 * The rows of one tab: the open messages first, as before, then the latest finished ones. Ten more
 * are read when the end of the list comes into sight, and the footer under the rows says that they
 * are being read, that the read failed (with a retry), or that the list ends there.
 */
export function Rows({
  rows,
  onOpen,
  variant,
  settled,
  active = true,
}: {
  rows: readonly Message[];
  onOpen: (message: Message) => void;
  variant: 'dialog' | 'sheet';
  /** The finished messages of this tab; without it the list shows what it is given and nothing more. */
  settled?: SettledMessages;
  /** The tab is the one shown; a tab out of sight reads no more pages. */
  active?: boolean;
}) {
  const { t } = useTranslation();
  const [revealed, setRevealed] = useState<string | null>(null);
  const [armed, setArmed] = useState<string | null>(null);
  const [confirming, setConfirming] = useState<string | null>(null);
  const [removeFailed, setRemoveFailed] = useState(false);
  // A press anywhere outside the chosen request lets it go and closes its trash.
  useReleaseOnOutsidePress(
    armed === null ? null : `[data-swipe-card="${requestKey(armed)}"]`,
    () => {
      setArmed(null);
      setRevealed(null);
    },
  );
  const confirmRemove = async (id: string) => {
    if (!settled) return;
    setRemoveFailed(false);
    try {
      await settled.remove(id);
      setConfirming(null);
    } catch {
      setRemoveFailed(true);
    }
  };
  const endRef = useSettledAtEnd(settled, active, rows.length);
  if (rows.length === 0 && !settled?.more)
    return <p className="message-list__empty">{t('messages.list.empty')}</p>;
  return (
    <>
      {settled?.failed && (
        <p className="summary-error" role="alert">
          {t('messages.list.setAsideFailed')}
        </p>
      )}
      <ul
        className="message-list__rows"
        data-trash={(variant === 'dialog' && settled !== undefined) || undefined}
      >
        {rows.map((message) =>
          settled && message.type === 'request' ? (
            <RequestItem
              key={message.id}
              message={message}
              variant={variant}
              revealed={revealed === message.id}
              onReveal={(open) => setRevealed(open ? message.id : null)}
              armed={armed === message.id}
              onArm={() => {
                setRevealed(null);
                setArmed(message.id);
              }}
              onOpen={() => onOpen(message)}
              onTrash={() => {
                setRevealed(null);
                setArmed(null);
                setRemoveFailed(false);
                setConfirming(message.id);
              }}
              confirm={
                confirming === message.id && (
                  <RemoveRequestConfirm
                    message={message}
                    busy={settled.removing === message.id}
                    failed={removeFailed}
                    onConfirm={() => void confirmRemove(message.id)}
                    onCancel={() => {
                      setConfirming(null);
                      setRemoveFailed(false);
                    }}
                  />
                )
              }
            />
          ) : (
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
          ),
        )}
      </ul>
      {settled?.ready && (
        <div ref={endRef}>
          <ArchiveListFooter
            hasMore={settled.more}
            loadingMore={settled.loadingMore}
            loadMoreFailed={settled.loadFailed}
            onRetry={settled.loadMore}
            className="message-list__footer"
            labels={FOOTER_LABELS}
            endTestId="message-list-end"
          />
        </div>
      )}
    </>
  );
}

const FOOTER_LABELS: ListFooterLabels = {
  loadMoreError: 'messages.list.loadFailed',
  loadingMore: 'messages.list.loadingMore',
  end: 'messages.list.end',
  retry: 'messages.list.retry',
};

/** Pages a tab's finished messages in as the end of the list comes into sight. */
function useSettledAtEnd(
  settled: SettledMessages | undefined,
  active: boolean,
  rowCount: number,
): RefObject<HTMLDivElement | null> {
  const endRef = useRef<HTMLDivElement>(null);
  useLoadMoreOnSight(endRef, active && settled !== undefined, rowCount, {
    hasMore: settled?.more ?? false,
    loadingMore: settled?.loadingMore ?? false,
    loadMoreFailed: settled?.loadFailed ?? false,
    loadMore: settled?.loadMore ?? noop,
  });
  return endRef;
}

const noop = () => {};
