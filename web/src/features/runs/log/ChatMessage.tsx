import {
  AlertCircleIcon,
  CheckCheckIcon,
  CheckIcon,
  ClockIcon,
  LoaderIcon,
  type LucideIcon,
} from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Badge } from '@/shared/ui/badge';
import { Button } from '@/shared/ui/button';
import { MarkdownView } from '@/shared/markdown/MarkdownView';
import { NoteImages } from '@/shared/ui/note-images/NoteImages';
import type { Bubble, NoteStage } from './noteDelivery';
import type { LogEvent } from './runLogModel';

/** The clock time of a timestamp, or nothing when there is none or it cannot be read. */
function clock(ts: string | undefined): string | null {
  if (!ts) return null;
  const date = new Date(ts);
  if (Number.isNaN(date.getTime())) return null;
  return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
}

function Time({ ts }: { ts: string | undefined }) {
  const text = clock(ts);
  return text ? (
    <time className="text-[11px] text-muted-foreground tabular-nums" dateTime={ts}>
      {text}
    </time>
  ) : null;
}

/**
 * What the agent said: left-aligned text with no bubble. It is Markdown once the message is whole;
 * the chunk that is still arriving stays plain text, so half a code fence does not flicker.
 */
export function AssistantMessage({
  seq,
  text,
  ts,
  streaming,
}: {
  seq: number;
  text: string;
  ts?: string;
  streaming: boolean;
}) {
  return (
    <div className="flex min-w-0 max-w-full flex-col items-start gap-0.5" data-seq={seq}>
      {streaming ? (
        <p className="m-0 text-sm leading-normal break-words whitespace-pre-wrap">{text}</p>
      ) : (
        <div className="min-w-0 max-w-full text-sm">
          <MarkdownView source={text} />
        </div>
      )}
      <Time ts={ts} />
    </div>
  );
}

const STAGE_ICONS: Record<NoteStage, LucideIcon> = {
  sending: LoaderIcon,
  failed: AlertCircleIcon,
  queued: ClockIcon,
  live: CheckIcon,
  resume: CheckIcon,
  hook: CheckIcon,
  brief: CheckIcon,
  plan: CheckIcon,
  delivered: CheckIcon,
  seen: CheckCheckIcon,
};

/** The delivery of a note, in words and an icon, so that colour is never the only sign. */
function DeliveryChip({ stage }: { stage: NoteStage }) {
  const { t } = useTranslation();
  const Icon = STAGE_ICONS[stage];
  return (
    <Badge variant={stage === 'failed' ? 'destructive' : 'muted'} data-stage={stage}>
      <Icon
        aria-hidden="true"
        className={stage === 'sending' ? 'animate-spin motion-reduce:animate-none' : undefined}
      />
      {t(`runLog.noteStage.${stage}`)}
    </Badge>
  );
}

/** A note the person sent: right-aligned, with its delivery under it, and a retry when it failed. */
export function NoteBubble({
  bubble,
  onRetry,
  onDiscard,
}: {
  bubble: Bubble;
  onRetry?: (localId: string) => void;
  onDiscard?: (localId: string) => void;
}) {
  const { t } = useTranslation();
  const { localId, failure } = bubble;
  const failed = failure !== undefined && localId !== undefined;
  return (
    <div
      className="flex w-full min-w-0 flex-col items-end gap-2 py-2"
      data-note-key={bubble.key}
      data-seq={bubble.key}
    >
      {/* A div, not a p: the unlayered reset of p in app.css would beat the padding utilities. */}
      <div
        className="max-w-[85%] rounded-xl bg-accent px-4 py-1.5 text-sm leading-normal break-words whitespace-pre-wrap text-accent-foreground"
        data-note-text
      >
        {bubble.text}
      </div>
      <NoteImages images={bubble.images} />
      <div className="flex flex-wrap items-center justify-end gap-2">
        <Time ts={bubble.ts} />
        <DeliveryChip stage={bubble.stage} />
      </div>
      {failed && (
        <div className="flex flex-wrap items-center justify-end gap-2" role="alert">
          <span className="text-xs text-destructive">
            {bubble.stage === 'queued'
              ? t('runLog.noteNotHanded', { reason: failure || t('runLog.noteFailed') })
              : failure || t('runLog.noteNotSent')}
          </span>
          <Button type="button" size="s" variant="outline" onClick={() => onRetry?.(localId)}>
            {t('runLog.noteRetry')}
          </Button>
          <Button type="button" size="s" variant="ghost" onClick={() => onDiscard?.(localId)}>
            {t('runLog.noteDiscard')}
          </Button>
        </div>
      )}
    </div>
  );
}

const STATUS_KEYS = {
  started: 'runLog.statusStarted',
  ended: 'runLog.statusEnded',
  error: 'runLog.statusError',
  warning: 'runLog.statusWarning',
  turn_started: 'runLog.statusTurnStarted',
  turn_ended: 'runLog.statusTurnEnded',
  run_boundary: 'runLog.runNumber',
} as const;

/** A line that says the session started or ended, or failed. */
export function StatusLine({ event }: { event: LogEvent }) {
  const { t } = useTranslation();
  const key = event.status ? STATUS_KEYS[event.status] : null;
  const error = event.status === 'error';
  return (
    <div
      className={
        error
          ? 'flex flex-wrap items-center justify-center gap-x-2 text-xs text-destructive'
          : 'flex flex-wrap items-center justify-center gap-x-2 text-xs text-muted-foreground'
      }
      data-seq={event.seq}
      data-kind={event.status}
    >
      {error && <AlertCircleIcon aria-hidden="true" className="size-3.5" />}
      <span>{key ? t(key) : ''}</span>
      {event.detail && <span className="break-words">{event.detail}</span>}
      <Time ts={event.ts} />
    </div>
  );
}

/** Three dots that pulse while the agent works; the pulse stops when motion is reduced. */
export function ActivityIndicator() {
  const { t } = useTranslation();
  return (
    <div
      className="flex items-center gap-2 px-1 pt-2 text-xs text-muted-foreground"
      data-activity="working"
    >
      <span aria-hidden="true" className="flex gap-1">
        {[0, 1, 2].map((i) => (
          <span
            key={i}
            className="size-1.5 rounded-full bg-muted-foreground motion-safe:animate-pulse"
            style={{ animationDelay: `${i * 160}ms` }}
          />
        ))}
      </span>
      {t('runLog.working')}
    </div>
  );
}
