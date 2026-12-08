import { useEffect, useState } from 'react';
import type { ProjectId } from '../../../shared/model/types';
import { RunLogDialog } from './RunLogDialog';
import { useNoteSender } from './useNoteSender';
import { useRunAgents } from './useRunAgents';
import { useRunSummary } from './useRunSummary';
import { useRunLog } from './useRunLog';
import { useTaskNotes } from './useTaskNotes';

/** A card's run log that follows the run it belongs to. */
export function RunLogModal({
  kind = 'dialog',
  projectId,
  taskId,
  title,
  workId,
  readOnly = false,
  exclusive = true,
  restoreToBoard,
  onClose,
  onStop,
  onStart,
  onStartOutOfOrder,
}: {
  kind?: 'dialog' | 'sheet';
  projectId: ProjectId;
  taskId: number;
  title: string;
  /** An earlier run of the card; the latest run when absent. */
  workId?: number;
  /** Opened from a completed card: read the log without a composer or run controls. */
  readOnly?: boolean;
  exclusive?: boolean;
  restoreToBoard?: boolean;
  onClose: () => void;
  /** Stops the run; resolves to `null` when it stopped, else the reason it did not. */
  onStop?: () => Promise<string | null>;
  /**
   * Starts the card's run; resolves to `null` when it was accepted, else the reason it was not. It
   * gets the agent a person chose, when it is not the card's own.
   */
  onStart?: (agentId?: string) => Promise<string | null>;
  /** Starts the run although a card before it in its epic is not done (a person's choice). */
  onStartOutOfOrder?: () => Promise<string | null>;
}) {
  // A note to a card that is not running starts a run (the card's, or the planning agent's
  // before the card has run); the log follows it.
  const [followKey, setFollowKey] = useState(0);
  const { log, status, error, loadEarlier, earlierError } = useRunLog(projectId, taskId, {
    workId,
    followKey,
  });
  const delivered = log.events.reduce((n, event) => (event.kind === 'user_note' ? n + 1 : n), 0);
  const { notes, refresh } = useTaskNotes(projectId, taskId, {
    live: log.live,
    refreshKey: `${delivered}:${log.live}`,
  });
  const { run, refresh: refreshRun } = useRunSummary(
    projectId,
    taskId,
    `${log.live}:${followKey}`,
    undefined,
    undefined,
    !readOnly,
  );
  const agents = useRunAgents(projectId, !readOnly);
  // A queued run becomes a running one without the log changing, so it is looked at again.
  const queued = !readOnly && run?.state === 'queued';
  useEffect(() => {
    if (!queued) return;
    const timer = setInterval(refreshRun, 3000);
    return () => clearInterval(timer);
  }, [queued, refreshRun]);
  const sender = useNoteSender(projectId, taskId, {
    refresh,
    onSent: (outcome) => {
      const started = outcome.resumedWorkId ?? outcome.startedWorkId ?? outcome.plannedWorkId;
      if (started !== null) setFollowKey((n) => n + 1);
    },
  });
  return (
    <RunLogDialog
      kind={kind}
      projectId={projectId}
      taskId={taskId}
      exclusive={exclusive}
      restoreToBoard={restoreToBoard}
      run={readOnly ? null : run}
      agents={readOnly ? undefined : agents}
      onStart={readOnly ? undefined : onStart}
      onStartOutOfOrder={readOnly ? undefined : onStartOutOfOrder}
      onStarted={
        readOnly
          ? undefined
          : () => {
              setFollowKey((n) => n + 1);
              refreshRun();
            }
      }
      onLoadEarlier={loadEarlier}
      earlierError={earlierError}
      title={title}
      log={log}
      status={status}
      error={error}
      notes={notes}
      locals={readOnly ? undefined : sender.locals}
      onRetryNote={readOnly ? undefined : (id) => void sender.retry(id)}
      onDiscardNote={readOnly ? undefined : sender.dismiss}
      onClose={onClose}
      onStop={readOnly ? undefined : onStop}
      onSendNote={readOnly ? undefined : sender.send}
    />
  );
}
