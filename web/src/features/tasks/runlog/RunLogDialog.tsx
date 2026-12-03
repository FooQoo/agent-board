import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { Agent } from '../../../shared/api/agents';
import { Surface } from '../../../shared/ui/surface/Surface';
import { ChatComposer, type ComposerMode } from './ChatComposer';
import { RunLogView } from './RunLogView';
import { RunStartBar } from './RunStartBar';
import { isAgentWorking } from './conversationModel';
import type { LocalNote } from './noteDelivery';
import type { RunLogState } from './runLogModel';
import type { TaskNote } from './taskNotes';
import type { RunSummary } from './useRunSummary';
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

/** The reasons a run stops for, which the bar says in words (see `runLog.stopReason`). */
const STOP_REASONS = new Set([
  'stopped_by_person',
  'retry_wait',
  'rate_limited',
  'auth_required',
  'failed',
  'ended_unmet',
  'denied',
  'stalled',
]);
/** A queued run that is not waiting for a slot: the agent can be changed to start it now. */
const WAITING_REASONS = new Set(['retry_wait', 'rate_limited', 'auth_required']);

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
  run = null,
  awaitingAnswer = false,
  agents,
  onStart,
  onStartOutOfOrder,
  onStarted,
  onLoadEarlier,
  earlierError = null,
  onRetryNote,
  onDiscardNote,
  actions,
  footer,
  exclusive = true,
  restoreToBoard,
  onClose,
  onStop,
  onSendNote,
}: {
  kind?: 'dialog' | 'sheet';
  /** Where the card's draft is kept. */
  projectId: string;
  taskId: number | string;
  /** The card's title, shown beside the name of the screen. */
  title: string;
  log: RunLogState;
  status: RunLogStatus;
  error?: string | null;
  /** The card's notes with their delivery, joined to the conversation. */
  notes?: readonly TaskNote[];
  /** The notes this browser is sending or could not send. */
  locals?: readonly LocalNote[];
  /** The card's run: queued or running, and whether a saved session can be resumed; `null` until read. */
  run?: RunSummary | null;
  /** A request's plan ended with a question left unanswered: the bar says so instead of a failure. */
  awaitingAnswer?: boolean;
  /** The agents the run can be resumed with (live, execution role, a tool), in ID order. */
  agents?: readonly Agent[];
  /**
   * Starts the run (a new session, or the saved one); resolves to `null` when accepted, else the
   * reason. It gets the chosen agent only when it is not the current one.
   */
  onStart?: (agentId?: string) => Promise<string | null>;
  /** Starts the run although a card before it in its epic is not done; offered after a confirmation. */
  onStartOutOfOrder?: () => Promise<string | null>;
  /** A start was accepted: the log reads on from the new run. */
  onStarted?: () => void;
  /** Reads the runs before the first event shown; absent when there are none. */
  onLoadEarlier?: (() => Promise<void>) | null;
  earlierError?: string | null;
  onRetryNote?: (localId: string) => void;
  onDiscardNote?: (localId: string) => void;
  /** Buttons at the right of the state line. */
  actions?: ReactNode;
  /** What sits under the conversation instead of the message field. */
  footer?: ReactNode;
  exclusive?: boolean;
  restoreToBoard?: boolean;
  onClose: () => void;
  /** Stops the run; resolves to `null` when it stopped, else the reason it did not. Shown as the field's button while the agent works. */
  onStop?: () => Promise<string | null>;
  /** Sends a note; its progress and failure show on its bubble in the conversation. */
  onSendNote?: (text: string) => Promise<void>;
}) {
  const { t } = useTranslation();
  const state = stateText(log, status, t);
  const active = run?.state === 'queued' || run?.state === 'running';
  const mode: ComposerMode = log.live ? 'live' : 'queue';
  const reason = !log.loaded || run === null ? t('runLog.noteConnecting') : null;
  const composer = onSendNote && (
    <ChatComposer
      projectId={projectId}
      taskId={taskId}
      mode={mode}
      disabledReason={reason}
      working={isAgentWorking(log.events, log.live)}
      onSend={onSendNote}
      onStop={onStop}
    />
  );
  // Under the log: the message field while a run is going, else the one button that starts it.
  // With no action callbacks (a read-only log opened from a completed card), nothing sits below.
  const interactive =
    onSendNote !== undefined ||
    onStart !== undefined ||
    onStartOutOfOrder !== undefined ||
    onStop !== undefined;
  let bottom: ReactNode = composer;
  const stopReason =
    run?.reason && STOP_REASONS.has(run.reason) ? t(`runLog.stopReason.${run.reason}`) : null;
  if (interactive && log.loaded && run !== null) {
    if (run.state === 'queued' && run.reason && WAITING_REASONS.has(run.reason)) {
      bottom = (
        <RunStartBar
          mode="resume"
          agents={agents}
          agentId={run.agentId}
          stopReason={stopReason}
          onStart={onStart}
          onStarted={onStarted}
        />
      );
    } else if (run.state === 'queued') {
      bottom = (
        <RunStartBar
          mode="queued"
          waitingReason={
            run.agentLimit && t('agentConnection.sessionLimitReached', { ...run.agentLimit })
          }
          onStart={onStart}
          onStop={onStop}
        />
      );
    } else if (!log.live && !active) {
      bottom = (
        <RunStartBar
          mode={run.savedSession ? 'resume' : 'run'}
          agents={agents}
          agentId={run.agentId}
          stopReason={stopReason}
          awaiting={awaitingAnswer}
          answersBlocked={run.answersBlocked}
          onStart={onStart}
          onStartOutOfOrder={onStartOutOfOrder}
          blockedBy={run.orderBlockedBy}
          onStarted={onStarted}
        />
      );
    }
  }
  return (
    <Surface
      kind={kind}
      title={t('runLog.title')}
      identity={title}
      closeLabel={t('runLog.close')}
      exclusive={exclusive}
      restoreToBoard={restoreToBoard}
      onClose={onClose}
      className="runlog-surface"
      footer={footer ?? bottom}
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
        earlierRuns={log.earlierRuns}
        onLoadEarlier={onLoadEarlier}
        earlierError={earlierError}
        end={log.end}
        neverRan={log.loaded && log.workId === null}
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
