import { ChevronDownIcon, ChevronRightIcon, TerminalIcon } from 'lucide-react';
import { memo, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { COLLAPSED_LINES, type LogEvent, type LogRow } from './runLogModel';

/** The clock time of an event's timestamp, or nothing when it has none or cannot be read. */
function clock(ts: string | undefined): string | null {
  if (!ts) return null;
  const date = new Date(ts);
  if (Number.isNaN(date.getTime())) return null;
  return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
}

function Time({ event }: { event: LogEvent }) {
  const text = clock(event.ts);
  return text ? (
    <time className="runlog-row__time" dateTime={event.ts}>
      {text}
    </time>
  ) : null;
}

/** The first `max` lines of `text`, and how many lines it has in all, without splitting all of it. */
function previewOf(text: string, max: number): { preview: string; lines: number } {
  let lines = 1;
  let cut = -1;
  for (let i = text.indexOf('\n'); i !== -1; i = text.indexOf('\n', i + 1)) {
    lines++;
    if (lines === max + 1) cut = i;
  }
  return { preview: cut === -1 ? text : text.slice(0, cut), lines };
}

/** A tool's output: the first lines, and a button that shows the rest (drawn only when asked for). */
function ToolOutput({
  event,
  open,
  onToggle,
}: {
  event: LogEvent;
  open: boolean;
  onToggle: (seq: number) => void;
}) {
  const { t } = useTranslation();
  const result = event.result;
  const output = result?.output ?? '';
  const { preview, lines } = useMemo(() => previewOf(output, COLLAPSED_LINES), [output]);
  if (!result) return null;
  const long = lines > COLLAPSED_LINES;
  const shown = open || !long ? output : preview;
  return (
    <div className="runlog-output" data-error={result.isError || undefined}>
      {result.isError && <span className="runlog-output__error">{t('runLog.toolError')}</span>}
      <div role="group" aria-label={t('runLog.toolOutput')}>
        <pre className="runlog-output__text">{shown}</pre>
      </div>
      {long && (
        <button
          type="button"
          className="runlog-output__toggle"
          aria-expanded={open}
          onClick={() => onToggle(event.seq)}
        >
          {open ? <ChevronDownIcon aria-hidden="true" /> : <ChevronRightIcon aria-hidden="true" />}
          {open ? t('runLog.showLess') : t('runLog.showAll', { lines })}
        </button>
      )}
      {result.truncated && (
        <p className="runlog-output__cut">{t('runLog.outputCut', { bytes: result.totalBytes })}</p>
      )}
    </div>
  );
}

const STATUS_KEYS = {
  started: 'runLog.statusStarted',
  ended: 'runLog.statusEnded',
  error: 'runLog.statusError',
  turn_started: 'runLog.statusTurnStarted',
  turn_ended: 'runLog.statusTurnEnded',
} as const;

/** The seq of the event whose output a row shows, which keys its expanded state. */
export function outputSeq(row: LogRow): number | null {
  if (row.type === 'tool') return row.result?.seq ?? null;
  return row.type === 'result' ? row.event.seq : null;
}

/**
 * One row of the conversation. Memoized: a row draws again only when its own row, or whether its
 * output is expanded, changes.
 */
export const RunLogRow = memo(function RunLogRow({
  row,
  open,
  onToggle,
}: {
  row: LogRow;
  open: boolean;
  onToggle: (seq: number) => void;
}) {
  const { t } = useTranslation();
  const { event } = row;
  switch (row.type) {
    case 'text':
      return (
        <div className="runlog-row runlog-row--text" data-seq={event.seq}>
          <p className="runlog-row__text">{event.text}</p>
          <Time event={event} />
        </div>
      );
    case 'note':
      return (
        <div className="runlog-row runlog-row--note" data-seq={event.seq}>
          <span className="runlog-row__who">{t('runLog.you')}</span>
          <p className="runlog-row__text">{event.text}</p>
          <Time event={event} />
        </div>
      );
    case 'status': {
      const key = event.status ? STATUS_KEYS[event.status] : null;
      return (
        <div
          className="runlog-row runlog-row--status"
          data-seq={event.seq}
          data-kind={event.status}
        >
          <span>{key ? t(key) : ''}</span>
          {event.detail && <span className="runlog-row__detail">{event.detail}</span>}
          <Time event={event} />
        </div>
      );
    }
    case 'tool':
      return (
        <div className="runlog-row runlog-row--tool" data-seq={event.seq}>
          <div className="runlog-tool">
            <TerminalIcon aria-hidden="true" />
            <span className="runlog-tool__name">{event.tool?.name}</span>
            <code className="runlog-tool__input">{event.tool?.input}</code>
            <Time event={event} />
          </div>
          {event.tool?.inputTruncated && (
            <p className="runlog-output__cut">{t('runLog.inputCut')}</p>
          )}
          {row.result && <ToolOutput event={row.result} open={open} onToggle={onToggle} />}
        </div>
      );
    case 'result':
      return (
        <div className="runlog-row runlog-row--tool" data-seq={event.seq}>
          <ToolOutput event={event} open={open} onToggle={onToggle} />
        </div>
      );
  }
});
