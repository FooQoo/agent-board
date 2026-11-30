import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Surface } from '../../../shared/ui/surface/Surface';
import { ChatComposer, type ComposerMode } from './ChatComposer';
import { RunLogView } from './RunLogView';
import { isAgentWorking } from './conversationModel';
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
 * state and any actions, the conversation, and the message field under it.
 */
export function RunLogDialog({
  kind = 'dialog',
  projectId,
  taskId,
  title,
  log,
  status,
  error = null,
  notes,
  locals,
  idleSend = null,
  onRetryNote,
  onDiscardNote,
  actions,
  footer,
  onClose,
  onStop,
  onSendNote,
}: {
  kind?: 'dialog' | 'sheet';
  /** Where the card's draft is kept. */
  projectId: string;
  taskId: number;
  /** The card's title, shown beside the name of the screen. */
  title: string;
  log: RunLogState;
  status: RunLogStatus;
  error?: string | null;
  /** The card's notes with their delivery, joined to the conversation. */
  notes?: readonly TaskNote[];
  /** The notes this browser is sending or could not send. */
  locals?: readonly LocalNote[];
  /**
   * What a note does while the run is not live: `resume` starts the card's saved session with it,
   * `queue` leaves it for the agent's next step. Without either the field is off.
   */
  idleSend?: 'resume' | 'queue' | null;
  onRetryNote?: (localId: string) => void;
  onDiscardNote?: (localId: string) => void;
  /** Buttons at the right of the state line. */
  actions?: ReactNode;
  /** What sits under the conversation instead of the message field. */
  footer?: ReactNode;
  onClose: () => void;
  /** Stops the run; resolves to `null` when it stopped, else the reason it did not. Shown as the field's button while the agent works. */
  onStop?: () => Promise<string | null>;
  /** Sends a note; its progress and failure show on its bubble in the conversation. */
  onSendNote?: (text: string) => Promise<void>;
}) {
  const { t } = useTranslation();
  const state = stateText(log, status, t);
  const mode: ComposerMode = log.live ? 'live' : (idleSend ?? 'live');
  let reason: string | null = null;
  if (!log.loaded) reason = t('runLog.noteConnecting');
  else if (!log.live && idleSend === null) reason = t('runLog.noteNotLive');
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
          <ChatComposer
            projectId={projectId}
            taskId={taskId}
            mode={mode}
            disabledReason={reason}
            working={isAgentWorking(log.events, log.live)}
            onSend={onSendNote}
            onStop={onStop}
          />
        ))
      }
    >
      <div className="runlog__bar">
        <span className="runlog__state" data-live={state.live} role="status">
          {state.text}
        </span>
        {actions}
      </div>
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
