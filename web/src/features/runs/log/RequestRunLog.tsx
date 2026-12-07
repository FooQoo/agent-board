import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ProjectId } from '../../../shared/api/contracts';
import { RunLogDialog } from './RunLogDialog';
import { useRunAgents } from './useRunAgents';
import { useRunLog } from './useRunLog';
import { useRunSummary } from './useRunSummary';
import { resumeRequestRun, stopRequestRun } from './requestRunApi';

/**
 * Tells whether the plan of a request waits for the answer to a question it left. The screen that
 * hosts the log supplies it, as the message the answer belongs to is not the log's.
 */
export type AwaitingAnswerHook = (projectId: ProjectId, requestId: string) => boolean;

const neverAwaiting: AwaitingAnswerHook = () => false;

/**
 * The run log of a request's planning run, with the same bar under it as a card's: while the plan
 * works, a note steers it and stop ends it; once it has stopped or ended, one button resumes it, with
 * a choice of agent (the same agent resumes its session, another starts a new one with the earlier
 * run logs). The log is the request's whole planning history, so a resumed run goes on below the
 * runs before it. A plan that ended with a question left unanswered is awaiting, not failed: the bar
 * says it waits for the answer (and why an answer could not resume it).
 */
export function RequestRunLog({
  kind = 'dialog',
  projectId,
  requestId,
  title,
  exclusive = true,
  restoreToBoard,
  useAwaitingAnswer = neverAwaiting,
  onClose,
}: {
  kind?: 'dialog' | 'sheet';
  projectId: ProjectId;
  requestId: string;
  /** What names the request in the log's title, such as its first words. */
  title: string;
  exclusive?: boolean;
  restoreToBoard?: boolean;
  useAwaitingAnswer?: AwaitingAnswerHook;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  // A resumed run is a new run: the log connects again and goes on after the last event it holds.
  const [followKey, setFollowKey] = useState(0);
  const [failure, setFailure] = useState<string | null>(null);
  const { log, status, error, loadEarlier, earlierError } = useRunLog(projectId, 0, {
    requestId,
    followKey,
  });
  const { run, refresh } = useRunSummary(projectId, 0, `${log.live}:${followKey}`, requestId);
  const agents = useRunAgents(projectId);
  // The request's plan can wait for the answer to a question it left: that is not a stop to resume.
  const awaitingAnswer = useAwaitingAnswer(projectId, requestId);
  // A queued run becomes a running one without the log changing, so it is looked at again.
  const queued = run?.state === 'queued';
  useEffect(() => {
    if (!queued) return;
    const timer = setInterval(refresh, 3000);
    return () => clearInterval(timer);
  }, [queued, refresh]);
  const followed = () => {
    setFollowKey((n) => n + 1);
    refresh();
  };
  return (
    <RunLogDialog
      kind={kind}
      projectId={projectId}
      taskId={`request-${requestId}`}
      title={title}
      exclusive={exclusive}
      restoreToBoard={restoreToBoard}
      run={run}
      awaitingAnswer={awaitingAnswer}
      agents={agents}
      log={log}
      status={status}
      error={error}
      onLoadEarlier={loadEarlier}
      earlierError={earlierError}
      actions={
        failure !== null && (
          <span className="text-xs text-destructive" role="alert">
            {failure || t('runLog.noteFailed')}
          </span>
        )
      }
      onStart={(agentId) => resumeRequestRun(projectId, requestId, { agentId })}
      onStarted={followed}
      onStop={async () => {
        const reason = await stopRequestRun(projectId, requestId);
        if (reason === null) refresh();
        return reason;
      }}
      onSendNote={async (text) => {
        setFailure(null);
        const reason = await resumeRequestRun(projectId, requestId, { note: text });
        if (reason === null) followed();
        else setFailure(reason);
      }}
      onClose={onClose}
    />
  );
}
