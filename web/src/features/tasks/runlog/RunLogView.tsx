import { ArrowDownIcon } from 'lucide-react';
import { useCallback, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { RunLogRow } from './RunLogRow';
import { type LogEvent, buildRows } from './runLogModel';
import type { RunLogStatus } from './useRunLog';
import './runlog.css';

/** How far from the bottom, in pixels, still counts as being at the bottom. */
const BOTTOM_SLACK = 24;

/**
 * The conversation of a run. While the reader is at the bottom it follows the newest event; once
 * the reader scrolls up it stays where it is and a "new events" button shows how many came, which
 * jumps back down.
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
  const rows = useMemo(() => buildRows(events), [events]);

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

  // New events: stay at the bottom while following, else leave the view where it is.
  useLayoutEffect(() => {
    if (followingRef.current) {
      toBottom();
      setSeen(events.length);
    }
  }, [events.length, toBottom]);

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
      <div
        className="runlog__scroll"
        ref={scroller}
        onScroll={onScroll}
        role="log"
        aria-label={t('runLog.log')}
        aria-live="off"
      >
        {omittedBefore > 0 && (
          <p className="runlog__omitted">{t('runLog.omitted', { count: omittedBefore })}</p>
        )}
        {rows.map((row) => (
          <RunLogRow key={row.event.seq} row={row} />
        ))}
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
