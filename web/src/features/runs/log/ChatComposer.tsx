import { ArrowUpIcon, ImageIcon, SquareIcon } from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import type { EditorAttachment } from '@/shared/ui/editor/attachmentTypes';
import { attachmentNoticeText } from '@/shared/ui/editor/AttachmentPanel';
import { ComposerThumbs } from '@/shared/ui/editor/ComposerThumbs';
import { useAttachmentState } from '@/shared/ui/editor/useAttachmentState';
import { keepFocusOnPress } from '@/shared/ui/keepFocus';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';
import { Textarea } from '@/shared/ui/textarea';
import { COUNTER_FROM, isCoarsePointer, readDraft, writeDraft } from './composerDraft';
import { NOTE_LIMIT } from './sendNote';
import './composer.css';

/** What a note does now: typed into the live session, left for the agent's next step, or resumes it. */
export type ComposerMode = 'live' | 'queue' | 'resume';

/** Without `field-sizing`, the field grows by its scroll height, up to the same limit. */
const MAX_FIELD_PX = 152;

/**
 * Sending empties the field, which would turn Send into Stop under the finger at once. For this long
 * after a note is sent the button stays Send, so a second tap cannot stop the run by accident.
 */
export const STOP_GUARD_MS = 1500;

/**
 * The message field at the bottom of the run log, as in a chat. It grows with its lines (about six,
 * then scrolls). On a computer Enter sends and Shift+Enter adds a line (never while an input method
 * is composing); on a phone Enter adds a line and the button sends. One button at the field's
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
  /** The card, or `request-<id>` for the request whose planning run it is; keys the draft. */
  taskId: number | string;
  /** What sending does; ignored while `disabledReason` is set. */
  mode: ComposerMode;
  /** Why a note cannot be sent now, or `null` when it can. */
  disabledReason: string | null;
  /** The agent is at work, so an empty field offers Stop. */
  working: boolean;
  /** Sends the note; its progress and failure show on its bubble. */
  onSend: (text: string, images: readonly EditorAttachment[]) => Promise<void>;
  /** Stops the run; resolves to `null` when it stopped, else the reason it did not. */
  onStop?: () => Promise<string | null>;
}) {
  const { t } = useTranslation();
  const [text, setText] = useState(() => readDraft(projectId, taskId));
  const [error, setError] = useState<string | null>(null);
  const [stopping, setStopping] = useState(false);
  const stoppingRef = useRef(false);
  const [guarded, setGuarded] = useState(false);
  const guardTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const field = useRef<HTMLTextAreaElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  const images = useAttachmentState({ resolveStoredUrl: () => '' });
  const addImages = (files: File[]) => {
    const pictures = files.filter((file) => file.type.startsWith('image/'));
    if (pictures.length > 0 && !off) images.addFiles(pictures);
  };
  const off = disabledReason !== null;
  const trimmed = text.trim();
  const length = [...text].length;
  const stop = !off && working && mode === 'live' && trimmed === '' && onStop !== undefined;
  const showStop = stop && !guarded;

  useEffect(() => () => clearTimeout(guardTimer.current), []);

  // On a computer the field is ready to type in; a touch screen would raise its keyboard over the log.
  useEffect(() => {
    if (isCoarsePointer() || off) return;
    field.current?.focus({ preventScroll: true });
  }, [off]);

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
    // The bubble keeps its own copies of the pictures, so the field can be emptied at once.
    void onSend(trimmed, images.attachments);
    images.clear();
    setText('');
    clearTimeout(guardTimer.current);
    setGuarded(true);
    guardTimer.current = setTimeout(() => setGuarded(false), STOP_GUARD_MS);
  };
  const doStop = async () => {
    if (!onStop || stoppingRef.current || stopping) return;
    stoppingRef.current = true;
    setStopping(true);
    setError(null);
    try {
      const failure = await onStop();
      if (failure !== null) setError(failure || t('runLog.stopFailed'));
    } finally {
      stoppingRef.current = false;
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
  const imagesOnly = !off && trimmed === '' && images.attachments.length > 0;
  const notice = images.error ? attachmentNoticeText(images.error, t) : null;
  const banner = off
    ? disabledReason
    : mode === 'resume'
      ? t('runLog.resumeBanner')
      : mode === 'queue'
        ? t('runLog.queueBanner')
        : null;
  return (
    <div
      className="runlog-composer flex flex-col gap-1.5"
      data-composer-mode={off ? 'off' : mode}
      role="group"
      aria-label={t('runLog.noteLabel')}
      onDragOver={(event) => {
        if (event.dataTransfer.types.includes('Files')) event.preventDefault();
      }}
      onDrop={(event) => {
        if (event.dataTransfer.files.length === 0) return;
        event.preventDefault();
        addImages(Array.from(event.dataTransfer.files));
      }}
    >
      {(banner || error || notice || imagesOnly) && (
        <p
          className={
            (error || notice) && !off
              ? 'm-0 text-xs text-destructive'
              : 'm-0 text-xs text-muted-foreground'
          }
          role={(error || notice) && !off ? 'alert' : 'status'}
        >
          {!off && (error || notice)
            ? (error ?? notice)
            : imagesOnly
              ? t('runLog.imagesNeedText')
              : banner}
        </p>
      )}
      {images.attachments.length > 0 && (
        <ComposerThumbs
          attachments={images.attachments}
          className="runlog-composer__thumbs"
          label={t('editor.attachmentsLabel')}
          removeLabel={(name) => t('askAi.removeImage', { name })}
          onRemove={images.remove}
        />
      )}
      <div className="flex items-end gap-2">
        <input
          ref={picker}
          className="hidden"
          type="file"
          accept="image/png,image/jpeg,image/webp,image/gif"
          multiple
          tabIndex={-1}
          aria-hidden="true"
          data-testid="composer-picker"
          onChange={(event) => {
            addImages(Array.from(event.currentTarget.files ?? []));
            event.currentTarget.value = '';
          }}
        />
        <Button
          type="button"
          size="m"
          iconOnly
          variant="ghost"
          disabled={off}
          aria-label={t('runLog.attachImages')}
          title={t('runLog.attachImages')}
          onClick={() => picker.current?.click()}
          {...keepFocusOnPress}
        >
          <ImageIcon aria-hidden="true" />
        </Button>
        <Textarea
          ref={field}
          // At least 16px on a touch screen, so iOS does not zoom in when the field gets the focus.
          className="min-h-(--btn-m-h) max-h-[9.5rem] flex-1 py-2 resize-none text-sm pointer-coarse:text-base"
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
          onPaste={(event) => {
            const files = Array.from(event.clipboardData.files);
            if (!files.some((file) => file.type.startsWith('image/'))) return;
            event.preventDefault();
            addImages(files);
          }}
        />
        {showStop ? (
          <Button
            type="button"
            size="m"
            iconOnly
            variant="destructive"
            busy={stopping}
            aria-label={t('runLog.stop')}
            title={t('runLog.stopNote')}
            onClick={() => void doStop()}
            {...keepFocusOnPress}
          >
            {stopping ? (
              <SpinnerIcon size="inherit" />
            ) : (
              <SquareIcon aria-hidden="true" className="fill-current" />
            )}
          </Button>
        ) : (
          <Button
            type="button"
            size="m"
            iconOnly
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
