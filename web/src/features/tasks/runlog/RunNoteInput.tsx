import { SendIcon } from 'lucide-react';
import { type KeyboardEvent, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { keepFocusOnPress } from '@/shared/ui/keepFocus';
import { Textarea } from '@/shared/ui/textarea';
import { NOTE_LIMIT } from './sendNote';

/**
 * The note field at the bottom of the run log: it grows with the lines typed (up to a few lines,
 * then scrolls), and sends the note to the live session. Enter adds a line, so a phone's keyboard
 * works as it does everywhere; Ctrl or Cmd with Enter sends. While the run is not live the field is
 * off and says why.
 */
export function RunNoteInput({
  disabledReason,
  onSend,
}: {
  /** Why a note cannot be sent now, or `null` when it can. */
  disabledReason: string | null;
  /** Sends the note; resolves to `null` when it was sent, else the reason it was not. */
  onSend: (text: string) => Promise<string | null>;
}) {
  const { t } = useTranslation();
  const [text, setText] = useState('');
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const off = disabledReason !== null;
  const trimmed = text.trim();

  const send = async () => {
    if (off || sending || trimmed === '') return;
    if ([...trimmed].length > NOTE_LIMIT) {
      setError(t('askAi.tooLong', { max: NOTE_LIMIT }));
      return;
    }
    setSending(true);
    setError(null);
    try {
      const failure = await onSend(trimmed);
      if (failure === null) setText('');
      else setError(failure || t('runLog.noteFailed'));
    } finally {
      setSending(false);
    }
  };
  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (
      event.key === 'Enter' &&
      (event.metaKey || event.ctrlKey) &&
      !event.nativeEvent.isComposing
    ) {
      event.preventDefault();
      void send();
    }
  };

  return (
    <div className="runlog-note">
      {(off || error) && (
        <p
          className="runlog-note__line"
          role={error && !off ? 'alert' : 'status'}
          data-error={Boolean(error && !off) || undefined}
        >
          {off ? disabledReason : error}
        </p>
      )}
      <div className="runlog-note__row">
        <Textarea
          className="runlog-note__field"
          aria-label={t('runLog.noteLabel')}
          placeholder={t('runLog.notePlaceholder')}
          title={t('runLog.noteHint')}
          rows={1}
          value={text}
          readOnly={sending}
          disabled={off}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={onKeyDown}
        />
        <Button
          type="button"
          size="m"
          className="runlog-note__send"
          disabled={off || sending || trimmed === ''}
          aria-label={t('runLog.noteSend')}
          onClick={() => void send()}
          {...keepFocusOnPress}
        >
          <SendIcon aria-hidden="true" />
          {t('runLog.noteSend')}
        </Button>
      </div>
    </div>
  );
}
