import type { ReactNode } from 'react';
import { useState } from 'react';
import { OctagonXIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../../shared/ui/button';
import { Surface } from '../../../shared/ui/surface/Surface';
import { RunNoteInput } from './RunNoteInput';
import { RunLogView } from './RunLogView';
import type { LocalNote } from './noteDelivery';
import type { RunLogState } from './runLogModel';
import type { TaskNote } from './taskNotes';
import type { RunLogStatus } from './useRunLog';

/** One line that says whether the run is still going, and how it ended. */
function stateText(
  log: RunLogState,
  status: RunLogStatus,
  t: (key: string, options?: Record<string, unknown>) => string,
): { text: string; live: boolean } {
  if (status === 'error') return { text: t('runLog.unavailable'), live: false };
  if (!log.loaded) return { text: t('runLog.connecting'), live: false };
  if (log.live) return { text: t('runLog.live'), live: true };
  if (log.end && log.end.exitCode !== null) {
    return { text: t('runLog.endedCode', { code: log.end.exitCode }), live: false };
  }
  if (log.end) return { text: t('runLog.endedSignal'), live: false };
  return { text: t('runLog.ended'), live: false };
}

/**
 * A card's run log as a modal on the board and a bottom sheet on a phone: a bar with the run's
 * state and any actions, the conversation, and an optional footer.
 */
export function RunLogDialog({
  kind = 'dialog',
  title,
  log,
  status,
  error = null,
  notes,
  locals,
  onRetryNote,
  onDiscardNote,
  actions,
  footer,
  onClose,
  onStop,
  onSendNote,
}: {
  kind?: 'dialog' | 'sheet';
  /** The card's title, shown beside the name of the screen. */
  title: string;
  log: RunLogState;
  status: RunLogStatus;
  error?: string | null;
  /** The card's notes with their delivery, joined to the conversation. */
  notes?: readonly TaskNote[];
  /** The notes this browser is sending or could not send. */
  locals?: readonly LocalNote[];
  onRetryNote?: (localId: string) => void;
  onDiscardNote?: (localId: string) => void;
  /** Buttons at the right of the state line. */
  actions?: ReactNode;
  /** What sits under the conversation, such as the note field. */
  footer?: ReactNode;
  onClose: () => void;
  /** Stops the run; resolves to `null` when it stopped, else the reason it did not. The button shows while the run is live. */
  onStop?: () => Promise<string | null>;
  /** Sends a note to the live session; resolves to `null` when sent, else the reason it was not. */
  onSendNote?: (text: string) => Promise<string | null>;
}) {
  const { t } = useTranslation();
  const state = stateText(log, status, t);
  const [stopping, setStopping] = useState(false);
  const [stopError, setStopError] = useState<string | null>(null);
  const stop = async () => {
    if (!onStop || stopping) return;
    setStopping(true);
    setStopError(null);
    try {
      const failure = await onStop();
      if (failure !== null) setStopError(failure || t('runLog.stopFailed'));
    } finally {
      setStopping(false);
    }
  };
  return (
    <Surface
      kind={kind}
      title={t('runLog.title')}
      identity={title}
      closeLabel={t('runLog.close')}
      onClose={onClose}
      className="runlog-surface"
      footer={
        footer ??
        (onSendNote && (
          <RunNoteInput
            disabledReason={
              !log.loaded ? t('runLog.noteConnecting') : log.live ? null : t('runLog.noteNotLive')
            }
            onSend={onSendNote}
          />
        ))
      }
    >
      <div className="runlog__bar">
        <span className="runlog__state" data-live={state.live} role="status">
          {state.text}
        </span>
        {actions}
        {onStop && log.live && (
          <Button
            type="button"
            size="s"
            variant="destructive"
            className="w-[8.5rem]"
            disabled={stopping}
            title={t('runLog.stopNote')}
            onClick={() => void stop()}
          >
            <OctagonXIcon aria-hidden="true" />
            {stopping ? t('runLog.stopping') : t('runLog.stop')}
          </Button>
        )}
      </div>
      {stopError && (
        <p className="runlog__error" role="alert">
          {stopError}
        </p>
      )}
      <RunLogView
        events={log.events}
        omittedBefore={log.omittedBefore}
        status={status}
        loaded={log.loaded}
        error={error}
        live={log.live}
        notes={notes}
        locals={locals}
        onRetryNote={onRetryNote}
        onDiscardNote={onDiscardNote}
      />
    </Surface>
  );
}
