import { ArrowUpIcon, SquareIcon } from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { keepFocusOnPress } from '@/shared/ui/keepFocus';
import { Textarea } from '@/shared/ui/textarea';
import { COUNTER_FROM, isCoarsePointer, readDraft, writeDraft } from './composerDraft';
import { NOTE_LIMIT } from './sendNote';

/** What a note does now: typed into the live session, left for the agent's next step, or resumes it. */
export type ComposerMode = 'live' | 'queue' | 'resume';

/** Without `field-sizing`, the field grows by its scroll height, up to the same limit. */
const MAX_FIELD_PX = 152;

/**
 * The message field at the bottom of the run log, as in a chat. It grows with its lines (about six,
 * then scrolls). On a computer Enter sends and Shift+Enter adds a line (never while an input method
 * is composing); on a phone Enter adds a line and the button sends. One round button at the field's
 * end sends, or, while the agent works and the field is empty, stops the run. A draft is kept for
 * the card while the tab lives. When the card cannot take a note the field is off and says why.
 */
export function ChatComposer({
  projectId,
  taskId,
  mode,
  disabledReason,
  working,
  onSend,
  onStop,
}: {
  projectId: string;
  taskId: number;
  /** What sending does; ignored while `disabledReason` is set. */
  mode: ComposerMode;
  /** Why a note cannot be sent now, or `null` when it can. */
  disabledReason: string | null;
  /** The agent is at work, so an empty field offers Stop. */
  working: boolean;
  /** Sends the note; its progress and failure show on its bubble. */
  onSend: (text: string) => Promise<void>;
  /** Stops the run; resolves to `null` when it stopped, else the reason it did not. */
  onStop?: () => Promise<string | null>;
}) {
  const { t } = useTranslation();
  const [text, setText] = useState(() => readDraft(projectId, taskId));
  const [error, setError] = useState<string | null>(null);
  const [stopping, setStopping] = useState(false);
  const field = useRef<HTMLTextAreaElement>(null);
  const off = disabledReason !== null;
  const trimmed = text.trim();
  const length = [...text].length;
  const stop = !off && working && mode === 'live' && trimmed === '' && onStop !== undefined;

  useEffect(() => {
    writeDraft(projectId, taskId, text);
  }, [projectId, taskId, text]);

  // Where `field-sizing: content` is missing, size the field by its content.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the text is what the height follows.
  useEffect(() => {
    const el = field.current;
    if (!el || (typeof CSS !== 'undefined' && CSS.supports?.('field-sizing', 'content'))) return;
    el.style.height = 'auto';
    el.style.height = `${Math.min(el.scrollHeight, MAX_FIELD_PX)}px`;
  }, [text]);

  const send = async () => {
    if (off || trimmed === '') return;
    if ([...trimmed].length > NOTE_LIMIT) {
      setError(t('askAi.tooLong', { max: NOTE_LIMIT }));
      return;
    }
    setError(null);
    setText('');
    await onSend(trimmed);
  };
  const doStop = async () => {
    if (!onStop || stopping) return;
    setStopping(true);
    setError(null);
    try {
      const failure = await onStop();
      if (failure !== null) setError(failure || t('runLog.stopFailed'));
    } finally {
      setStopping(false);
    }
  };
  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key !== 'Enter' || event.nativeEvent.isComposing || event.keyCode === 229) return;
    if (event.shiftKey || event.altKey) return;
    const withModifier = event.metaKey || event.ctrlKey;
    if (withModifier || !isCoarsePointer()) {
      event.preventDefault();
      void send();
    }
  };

  const sendLabel = mode === 'resume' ? t('runLog.sendAndResume') : t('runLog.noteSend');
  const banner = off
    ? disabledReason
    : mode === 'resume'
      ? t('runLog.resumeBanner')
      : mode === 'queue'
        ? t('runLog.queueBanner')
        : null;
  return (
    <div className="flex flex-col gap-1.5" data-composer-mode={off ? 'off' : mode}>
      {(banner || error) && (
        <p
          className={
            error && !off ? 'm-0 text-xs text-destructive' : 'm-0 text-xs text-muted-foreground'
          }
          role={error && !off ? 'alert' : 'status'}
        >
          {error && !off ? error : banner}
        </p>
      )}
      <div className="flex items-end gap-2">
        <Textarea
          ref={field}
          className="min-h-10 max-h-[9.5rem] flex-1 resize-none text-base md:text-sm"
          aria-label={t('runLog.noteLabel')}
          placeholder={
            mode === 'resume' ? t('runLog.resumePlaceholder') : t('runLog.notePlaceholder')
          }
          title={t('runLog.noteHint')}
          rows={1}
          value={text}
          disabled={off}
          onChange={(event) => {
            setText(event.target.value);
            if (error) setError(null);
          }}
          onKeyDown={onKeyDown}
        />
        {stop ? (
          <Button
            type="button"
            size="m"
            iconOnly
            variant="destructive"
            className="rounded-full"
            disabled={stopping}
            aria-label={stopping ? t('runLog.stopping') : t('runLog.stop')}
            title={t('runLog.stopNote')}
            onClick={() => void doStop()}
            {...keepFocusOnPress}
          >
            <SquareIcon aria-hidden="true" className="fill-current" />
          </Button>
        ) : (
          <Button
            type="button"
            size="m"
            iconOnly
            className="rounded-full"
            disabled={off || trimmed === ''}
            aria-label={sendLabel}
            title={sendLabel}
            onClick={() => void send()}
            {...keepFocusOnPress}
          >
            <ArrowUpIcon aria-hidden="true" />
          </Button>
        )}
      </div>
      {!off && length >= COUNTER_FROM && (
        <p
          className={
            length > NOTE_LIMIT
              ? 'm-0 text-right text-xs text-destructive'
              : 'm-0 text-right text-xs text-muted-foreground'
          }
        >
          {length.toLocaleString()} / {NOTE_LIMIT.toLocaleString()}
        </p>
      )}
    </div>
  );
}
