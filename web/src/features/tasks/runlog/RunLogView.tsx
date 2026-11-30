import { useVirtualizer } from '@tanstack/react-virtual';
import { ArrowDownIcon } from 'lucide-react';
import { useCallback, useLayoutEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { observeRectWithFallback } from '../model/useLoadMoreAtEnd';
import { RunLogRow, outputSeq } from './RunLogRow';
import { type LogEvent, type LogRow, NO_ROWS, type RowsState, extendRows } from './runLogModel';
import type { RunLogStatus } from './useRunLog';
import './runlog.css';

/** How far from the bottom, in pixels, still counts as being at the bottom. */
const BOTTOM_SLACK = 24;
/** The space between two rows, and above the first and below the last. */
const ROW_GAP = 10;
const EDGE_PADDING = 8;
/** How many rows beyond the view are drawn on each side. */
const OVERSCAN = 8;

/** A row's height before it is measured. */
function estimateRow(row: LogRow | undefined): number {
  switch (row?.type) {
    case 'text':
      return 48;
    case 'note':
      return 66;
    case 'status':
      return 20;
    case 'result':
      return 110;
    case 'tool':
      return row.result ? 130 : 28;
    default:
      return 48;
  }
}

/** The rows of `events`, built on from the previous rows when the events only grew. */
function useRows(events: readonly LogEvent[]): LogRow[] {
  const built = useRef<RowsState>(NO_ROWS);
  const source = useRef<readonly LogEvent[] | null>(null);
  if (source.current !== events) {
    built.current = extendRows(built.current, events);
    source.current = events;
  }
  return built.current.rows;
}

/**
 * The conversation of a run. While the reader is at the bottom it follows the newest event; once
 * the reader scrolls up it stays where it is and a "new events" button shows how many came, which
 * jumps back down. Only the rows near the view are drawn, so a log of thousands of events costs
 * what a screenful does.
 */
export function RunLogView({
  events,
  omittedBefore = 0,
  status,
  loaded,
  error = null,
}: {
  events: readonly LogEvent[];
  omittedBefore?: number;
  status: RunLogStatus;
  /** The first snapshot has arrived. */
  loaded: boolean;
  error?: string | null;
}) {
  const { t } = useTranslation();
  const scroller = useRef<HTMLDivElement>(null);
  const [following, setFollowing] = useState(true);
  const followingRef = useRef(true);
  // How many events the reader had in view when they scrolled up.
  const [seen, setSeen] = useState(events.length);
  const rows = useRows(events);
  // The outputs the reader opened, by the seq of the result; kept here because a row far from the
  // view is not drawn, and must come back open.
  const [open, setOpen] = useState<ReadonlySet<number>>(() => new Set());
  const toggle = useCallback((seq: number) => {
    setOpen((held) => {
      const next = new Set(held);
      if (!next.delete(seq)) next.add(seq);
      return next;
    });
  }, []);

  const virtualizer = useVirtualizer<HTMLElement, Element>({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: (index) => estimateRow(rows[index]),
    getItemKey: (index) => rows[index]?.event.seq ?? index,
    overscan: OVERSCAN,
    gap: ROW_GAP,
    paddingStart: EDGE_PADDING,
    paddingEnd: EDGE_PADDING,
    observeElementRect: observeRectWithFallback,
  });

  const toBottom = useCallback(() => {
    const el = scroller.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, []);
  const follow = useCallback(
    (on: boolean) => {
      followingRef.current = on;
      setFollowing(on);
      setSeen(events.length);
    },
    [events.length],
  );

  // After each draw: while following, stay at the bottom (a row measured taller than its estimate
  // moves the bottom), else leave the view where it is. The scroll metrics are read once per draw.
  useLayoutEffect(() => {
    if (!followingRef.current) return;
    const el = scroller.current;
    if (el && el.scrollHeight - el.clientHeight - el.scrollTop > 1) el.scrollTop = el.scrollHeight;
    setSeen(events.length);
  });

  const onScroll = () => {
    const el = scroller.current;
    if (!el) return;
    const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight <= BOTTOM_SLACK;
    if (atBottom !== followingRef.current) follow(atBottom);
  };
  const unseen = following ? 0 : Math.max(0, events.length - seen);

  let notice: string | null = null;
  if (error) notice = error;
  else if (!loaded) notice = t('runLog.connecting');
  else if (events.length === 0)
    notice = status === 'ended' ? t('runLog.empty') : t('runLog.waiting');

  return (
    <div className="runlog">
      {omittedBefore > 0 && (
        <p className="runlog__omitted">{t('runLog.omitted', { count: omittedBefore })}</p>
      )}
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
              const row = rows[item.index] as LogRow;
              const seq = outputSeq(row);
              return (
                <div
                  key={item.key}
                  ref={virtualizer.measureElement}
                  data-index={item.index}
                  className="runlog__item"
                  style={{ transform: `translateY(${item.start}px)` }}
                >
                  <RunLogRow row={row} open={seq !== null && open.has(seq)} onToggle={toggle} />
                </div>
              );
            })}
          </div>
        )}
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
      {unseen > 0 && (
        <button
          type="button"
          className="runlog__new"
          onClick={() => {
            toBottom();
            follow(true);
          }}
        >
          <ArrowDownIcon aria-hidden="true" />
          {unseen === 1 ? t('runLog.newEventsOne') : t('runLog.newEventsMany', { count: unseen })}
        </button>
      )}
    </div>
  );
}
