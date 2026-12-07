import { useVirtualizer } from '@tanstack/react-virtual';
import { ArrowDownIcon, ChevronsUpIcon } from 'lucide-react';
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';
import { observeRectWithFallback } from '@/shared/lib/scroll/useLoadMoreAtEnd';
import { ActivityIndicator } from './ChatMessage';
import { RunLogRow, rowKey } from './RunLogRow';
import { estimateRow, useChat } from './chatRows';
import type { ChatRow, LocalNote } from './noteDelivery';
import type { LogEvent, RunLogEnd } from './runLogModel';
import type { TaskNote } from './taskNotes';
import { useAnnouncements } from './useAnnouncements';
import type { RunLogStatus } from './useRunLog';
import './runlog.css';

const NO_KEYS: ReadonlySet<string> = new Set();
/** How far from the bottom, in pixels, still counts as being at the bottom. */
const BOTTOM_SLACK = 24;
/** The space between two rows, and above the first and below the last. */
const ROW_GAP = 10;
const EDGE_PADDING = 8;
/** How many rows beyond the view are drawn on each side. */
const OVERSCAN = 8;

/**
 * The rows with the newest run's separator told how that run stands: going, or ended with what the
 * end frame says (its exit code and its usage). Only that one row is replaced; every other row keeps its identity.
 */
function withCurrentRun(rows: ChatRow[], live: boolean, end: RunLogEnd | null): ChatRow[] {
  let at = rows.length - 1;
  while (at >= 0 && rows[at]?.type !== 'run') at -= 1;
  const row = rows[at];
  if (row?.type !== 'run' || !row.event.boundary) return rows;
  const boundary = row.event.boundary;
  let next: ChatRow = row;
  if (live) next = { ...row, running: true };
  else if (end) {
    // The end frame carries the exit code and the usage of the run that was live.
    const exitCode = end.exitCode !== null && boundary.exitCode === undefined ? end.exitCode : null;
    const usage = end.usage && !boundary.usage ? end.usage : null;
    if (exitCode !== null || usage !== null)
      next = {
        ...row,
        event: {
          ...row.event,
          boundary: {
            ...boundary,
            ...(exitCode !== null && { exitCode }),
            ...(usage !== null && { usage }),
          },
        },
      };
  }
  return next === row ? rows : rows.map((each, index) => (index === at ? next : each));
}

/**
 * The conversation of a run. While the reader is at the bottom it follows the newest event; once
 * the reader scrolls up it stays where it is and a button shows how many new messages came (tool
 * calls do not count), which jumps back down. Only the rows near the view are drawn, so a log of thousands of events costs
 * what a screenful does.
 */
export function RunLogView({
  events,
  onLoadEarlier,
  earlierError = null,
  end = null,
  neverRan = false,
  status,
  loaded,
  error = null,
  live = false,
  notes,
  locals,
  onRetryNote,
  onDiscardNote,
}: {
  events: readonly LogEvent[];
  /**
   * Loads the runs before the first event shown. The control floats over the top of the
   * conversation and shows only with it.
   */
  onLoadEarlier?: (() => Promise<void>) | null;
  earlierError?: string | null;
  /** How the newest run ended, once it has. */
  end?: RunLogEnd | null;
  /** The card has no run, so there is nothing to show yet. */
  neverRan?: boolean;
  status: RunLogStatus;
  /** The first snapshot has arrived. */
  loaded: boolean;
  error?: string | null;
  /** The run is live, so the agent may be at work. */
  live?: boolean;
  /** The card's notes with their delivery, joined to the conversation. */
  notes?: readonly TaskNote[];
  /** The notes this browser is sending or could not send. */
  locals?: readonly LocalNote[];
  onRetryNote?: (localId: string) => void;
  onDiscardNote?: (localId: string) => void;
}) {
  const { t } = useTranslation();
  const scroller = useRef<HTMLDivElement>(null);
  const [following, setFollowing] = useState(true);
  const followingRef = useRef(true);
  const chat = useChat(events, live, notes, locals);
  const { working } = chat;
  const rows = useMemo(() => withCurrentRun(chat.rows, live, end), [chat.rows, live, end]);
  const [loadingEarlier, setLoadingEarlier] = useState(false);
  // The row at the top before earlier runs came in: it is put back at the top once they have.
  const anchor = useRef<string | null>(null);
  // What counts as news: the agent's messages and the notes, not the tool calls between them.
  const messages = useMemo(
    () => rows.reduce((n, row) => (row.type === 'message' || row.type === 'bubble' ? n + 1 : n), 0),
    [rows],
  );
  // How many messages the reader had in view when they scrolled up.
  const [seen, setSeen] = useState(messages);
  const announcement = useAnnouncements(rows, working, live, loaded);
  // The groups and outputs the reader opened; kept here because a row far from the view is not
  // drawn, and must come back as the reader left it.
  const [opened, setOpened] = useState<ReadonlySet<string>>(() => new Set());
  const toggle = useCallback((key: string) => {
    setOpened((held) => {
      const next = new Set(held);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  }, []);

  const virtualizer = useVirtualizer<HTMLElement, Element>({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: (index) => estimateRow(rows[index]),
    getItemKey: (index) => (rows[index] ? rowKey(rows[index] as ChatRow) : index),
    overscan: OVERSCAN,
    gap: ROW_GAP,
    paddingStart: EDGE_PADDING,
    paddingEnd: EDGE_PADDING,
    observeElementRect: observeRectWithFallback,
  });

  const loadEarlier = async () => {
    if (!onLoadEarlier) return;
    const first = rows[0];
    anchor.current = first ? rowKey(first) : null;
    setLoadingEarlier(true);
    try {
      await onLoadEarlier();
    } finally {
      setLoadingEarlier(false);
    }
  };

  const toBottom = useCallback(() => {
    const el = scroller.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, []);
  const follow = useCallback(
    (on: boolean) => {
      followingRef.current = on;
      setFollowing(on);
      setSeen(messages);
    },
    [messages],
  );

  // After each draw: while following, stay at the bottom (a row measured taller than its estimate
  // moves the bottom), else leave the view where it is. The scroll metrics are read once per draw.
  useLayoutEffect(() => {
    if (!followingRef.current) return;
    const el = scroller.current;
    if (el && el.scrollHeight - el.clientHeight - el.scrollTop > 1) el.scrollTop = el.scrollHeight;
    setSeen(messages);
  });

  // Earlier runs came in above: keep the row the reader was at in view, not the new top.
  useLayoutEffect(() => {
    const key = anchor.current;
    if (key === null) return;
    const index = rows.findIndex((row) => rowKey(row) === key);
    if (index > 0) {
      anchor.current = null;
      virtualizer.scrollToIndex(index, { align: 'start' });
    }
  });

  // The composer growing or the keyboard opening shrinks this view: while following, stay at the
  // bottom, so the newest message is not hidden under it.
  useEffect(() => {
    const el = scroller.current;
    if (!el || typeof ResizeObserver === 'undefined') return undefined;
    const watch = new ResizeObserver(() => {
      if (followingRef.current) el.scrollTop = el.scrollHeight;
    });
    watch.observe(el);
    // The keyboard of a phone shrinks the visual viewport before it resizes the sheet.
    const pin = () => {
      if (followingRef.current) el.scrollTop = el.scrollHeight;
    };
    window.visualViewport?.addEventListener('resize', pin);
    return () => {
      watch.disconnect();
      window.visualViewport?.removeEventListener('resize', pin);
    };
  }, []);

  const onScroll = () => {
    const el = scroller.current;
    if (!el) return;
    const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight <= BOTTOM_SLACK;
    if (atBottom !== followingRef.current) follow(atBottom);
  };
  const unseen = following ? 0 : Math.max(0, messages - seen);

  let notice: string | null = null;
  if (error) notice = error;
  else if (!loaded) notice = t('runLog.connecting');
  else if (neverRan) notice = t('runLog.noRun');
  else if (events.length === 0)
    notice = status === 'ended' ? t('runLog.empty') : t('runLog.waiting');

  return (
    <div className="runlog">
      <div
        className="runlog__scroll"
        ref={scroller}
        onScroll={onScroll}
        role="log"
        aria-label={t('runLog.log')}
        aria-live="off"
      >
        {rows.length > 0 && (
          <div className="runlog__list" style={{ height: virtualizer.getTotalSize() }}>
            {virtualizer.getVirtualItems().map((item) => {
              const row = rows[item.index] as ChatRow;
              const last = item.index === rows.length - 1;
              return (
                <div
                  key={item.key}
                  ref={virtualizer.measureElement}
                  data-index={item.index}
                  className="runlog__item"
                  style={{ transform: `translateY(${item.start}px)` }}
                >
                  <RunLogRow
                    row={row}
                    opened={row.type === 'tools' || row.type === 'subagent' ? opened : NO_KEYS}
                    streaming={last && working && row.type === 'message'}
                    running={last && working && row.type === 'tools'}
                    onToggle={toggle}
                    onRetry={onRetryNote}
                    onDiscard={onDiscardNote}
                  />
                </div>
              );
            })}
          </div>
        )}
        {working && rows.length > 0 && <ActivityIndicator />}
        {notice && (
          <p className="runlog__notice" role={error ? 'alert' : 'status'}>
            {notice}
          </p>
        )}
        {status === 'reconnecting' && (
          <p className="runlog__notice" role="status">
            {t('runLog.reconnecting')}
          </p>
        )}
      </div>
      {onLoadEarlier && (
        <div className="runlog__earlier">
          <Button
            type="button"
            size="s"
            className="runlog__float"
            busy={loadingEarlier}
            onClick={() => void loadEarlier()}
          >
            {loadingEarlier ? (
              <SpinnerIcon size="inherit" />
            ) : (
              <ChevronsUpIcon aria-hidden="true" />
            )}
            {t('runLog.loadEarlier')}
          </Button>
          {earlierError && (
            <p className="runlog__earlier-error" role="alert">
              {t('runLog.earlierFailed', { reason: earlierError })}
            </p>
          )}
        </div>
      )}
      {unseen > 0 && (
        <Button
          type="button"
          size="s"
          className="runlog__float runlog__new"
          onClick={() => {
            toBottom();
            follow(true);
          }}
        >
          <ArrowDownIcon aria-hidden="true" />
          {unseen === 1
            ? t('runLog.newMessagesOne')
            : t('runLog.newMessagesMany', { count: unseen })}
        </Button>
      )}
      <div className="sr-only" role="status" aria-live="polite" aria-atomic="true">
        {announcement}
      </div>
    </div>
  );
}
