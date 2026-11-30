import { ChevronDownIcon, ChevronRightIcon, TerminalIcon } from 'lucide-react';
import { useState } from 'react';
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

/** A tool's output: the first lines, and a button that shows the rest. */
function ToolOutput({ event }: { event: LogEvent }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const result = event.result;
  if (!result) return null;
  const lines = result.output.split('\n');
  const long = lines.length > COLLAPSED_LINES;
  const shown = open || !long ? result.output : lines.slice(0, COLLAPSED_LINES).join('\n');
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
          onClick={() => setOpen(!open)}
        >
          {open ? <ChevronDownIcon aria-hidden="true" /> : <ChevronRightIcon aria-hidden="true" />}
          {open ? t('runLog.showLess') : t('runLog.showAll', { lines: lines.length })}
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

/** One row of the conversation. */
export function RunLogRow({ row }: { row: LogRow }) {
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
          {row.result && <ToolOutput event={row.result} />}
        </div>
      );
    case 'result':
      return (
        <div className="runlog-row runlog-row--tool" data-seq={event.seq}>
          <ToolOutput event={event} />
        </div>
      );
  }
}
