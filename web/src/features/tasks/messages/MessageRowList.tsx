import { Trash2Icon } from 'lucide-react';
import { type RefObject, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { Message } from '@/shared/data/api/contracts';
import { Button } from '@/shared/ui/button';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';
import {
  ArchiveListFooter,
  type ListFooterLabels,
} from '../../../shared/ui/list-footer/ArchiveListFooter';
import { useLoadMoreOnSight } from '@/shared/lib/scroll/useLoadMoreAtEnd';
import type { MessageKindTab } from './model/messages';
import { canSetAside } from './model/settled';
import { useReleaseOnOutsidePress } from '@/shared/lib/gesture/useReleaseOnOutsidePress';
import { MessageRow } from './MessageRow';
import { RemoveRequestConfirm } from './RemoveRequestConfirm';
import { messageKey, RequestItem } from './RequestItem';
import { SwipeTrash } from './SwipeTrash';
import type { SettledMessages } from './useSettledMessages';

/**
 * One question of the list. A question that is over, or an answer no AI has taken in, can be set
 * aside the same way a request is: a hold chooses the row (a focus ring shows) and a left swipe
 * then shows the trash, on the PC and on the phone; a short tap opens the question, and a sideways
 * move on a row that is not chosen switches the tabs. A trash button beside the row reaches the
 * same removal from the keyboard (and on pointer hover on the PC). A question that waits for an
 * answer cannot be set aside: it needs an answer first. The requests are `RequestItem`s.
 */
function MessageItem({
  message,
  variant,
  revealed,
  busy = false,
  onReveal,
  armed,
  onArm,
  onOpen,
  onDismiss,
}: {
  message: Message;
  variant: 'dialog' | 'sheet';
  revealed: boolean;
  busy?: boolean;
  onReveal: (open: boolean) => void;
  armed: boolean;
  onArm: () => void;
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
  return (
    <li className={variant === 'dialog' ? 'message-item message-item--pc' : 'message-item'}>
      <SwipeTrash
        revealed={revealed}
        busy={busy}
        onReveal={onReveal}
        onDismiss={onDismiss}
        label={label}
        bodyClassName="message-item__body"
        hold={{ armed, onArm }}
        itemKey={messageKey(message.id)}
      >
        {({ consumesClick }) => (
          <MessageRow
            message={message}
            onOpen={() => {
              if (busy || consumesClick()) return;
              // An open row first closes the tile a swipe showed; a tap then opens the message.
              if (revealed) onReveal(false);
              else onOpen();
            }}
          />
        )}
      </SwipeTrash>
      <Button
        type="button"
        variant="ghost"
        size="s"
        iconOnly
        busy={busy}
        className={
          variant === 'dialog'
            ? 'message-item__trash'
            : 'message-item__trash message-item__trash--keys'
        }
        aria-label={label}
        title={label}
        onClick={onDismiss}
      >
        {busy ? <SpinnerIcon size="inherit" /> : <Trash2Icon aria-hidden="true" />}
      </Button>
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
  // Each request's removal is its own: one on its way, or refused, never shows on another row.
  const [pending, setPending] = useState<ReadonlySet<string>>(new Set());
  const pendingRef = useRef(new Set<string>());
  const [failed, setFailed] = useState<ReadonlySet<string>>(new Set());
  const mark = (set: ReadonlySet<string>, id: string, on: boolean) => {
    const next = new Set(set);
    if (on) next.add(id);
    else next.delete(id);
    return next;
  };
  // A press anywhere outside the chosen row lets it go and closes its trash.
  useReleaseOnOutsidePress(
    armed === null ? null : `[data-swipe-card="${messageKey(armed)}"]`,
    () => {
      setArmed(null);
      setRevealed(null);
    },
  );
  const confirmRemove = async (id: string) => {
    if (!settled || pendingRef.current.has(id)) return;
    pendingRef.current.add(id);
    setPending((current) => mark(current, id, true));
    setFailed((current) => mark(current, id, false));
    try {
      await settled.remove(id);
      setConfirming((current) => (current === id ? null : current));
    } catch {
      setFailed((current) => mark(current, id, true));
    } finally {
      pendingRef.current.delete(id);
      setPending((current) => mark(current, id, false));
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
                setConfirming(message.id);
              }}
              confirm={
                confirming === message.id && (
                  <RemoveRequestConfirm
                    message={message}
                    busy={pending.has(message.id)}
                    failed={failed.has(message.id)}
                    onConfirm={() => void confirmRemove(message.id)}
                    onCancel={() => {
                      setConfirming(null);
                      setFailed((current) => mark(current, message.id, false));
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
              busy={settled?.pending?.has(message.id) ?? false}
              onReveal={(open) => setRevealed(open ? message.id : null)}
              armed={armed === message.id}
              onArm={() => {
                setRevealed(null);
                setArmed(message.id);
              }}
              onOpen={() => onOpen(message)}
              onDismiss={
                settled && canSetAside(message)
                  ? () => {
                      setArmed(null);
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
