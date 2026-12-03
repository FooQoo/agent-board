import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ProjectId } from '../../../shared/api/contracts';
import { startRun, stopRun } from '../../../shared/api/epicRun';
import { RunLogDialog } from './RunLogDialog';
import { useRunAgents } from './useRunAgents';
import { useRunLog } from './useRunLog';
import { useRunSummary } from './useRunSummary';

/**
 * The run log of an epic's run, with the same bar under it as a card's: while the agent works, a
 * note steers it and stop ends it; once it has stopped or ended, one button continues it, with a
 * choice of agent (the same agent resumes its session, another starts a new one with the earlier
 * run logs). The run belongs to the epic, so the log is the same whichever cards are done, and a
 * continued run goes on below the runs before it.
 */
export function EpicRunLog({
  kind = 'dialog',
  projectId,
  epicId,
  title,
  readOnly = false,
  exclusive = true,
  restoreToBoard,
  onClose,
}: {
  kind?: 'dialog' | 'sheet';
  projectId: ProjectId | string;
  epicId: string;
  /** What names the epic in the log's title. */
  title: string;
  /** Opened from a completed card: read the log without a composer or run controls. */
  readOnly?: boolean;
  exclusive?: boolean;
  restoreToBoard?: boolean;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const project = projectId as ProjectId;
  // A continued run is a new run: the log connects again and goes on after the last event it holds.
  const [followKey, setFollowKey] = useState(0);
  const [failure, setFailure] = useState<string | null>(null);
  const { log, status, error, loadEarlier, earlierError } = useRunLog(project, 0, {
    epicId,
    followKey,
  });
  const { run, refresh } = useRunSummary(
    project,
    0,
    `${log.live}:${followKey}`,
    undefined,
    epicId,
    !readOnly,
  );
  const agents = useRunAgents(project, !readOnly);
  // A queued run becomes a running one without the log changing, so it is looked at again.
  const queued = !readOnly && run?.state === 'queued';
  useEffect(() => {
    if (!queued) return;
    const timer = setInterval(refresh, 3000);
    return () => clearInterval(timer);
  }, [queued, refresh]);
  const followed = () => {
    setFollowKey((n) => n + 1);
    refresh();
  };
  const begin = async (options: { agentId?: string; note?: string }) => {
    const result = await startRun(project, epicId, options);
    return 'error' in result ? result.error : null;
  };
  return (
    <RunLogDialog
      kind={kind}
      projectId={project}
      taskId={`epic-${epicId}`}
      title={title}
      exclusive={exclusive}
      restoreToBoard={restoreToBoard}
      run={readOnly ? null : run}
      agents={readOnly ? undefined : agents}
      log={log}
      status={status}
      error={error}
      onLoadEarlier={loadEarlier}
      earlierError={earlierError}
      actions={
        !readOnly &&
        failure !== null && (
          <span className="text-xs text-destructive" role="alert">
            {failure || t('runLog.noteFailed')}
          </span>
        )
      }
      onStart={readOnly ? undefined : (agentId) => begin({ agentId })}
      onStarted={readOnly ? undefined : followed}
      onStop={
        readOnly
          ? undefined
          : async () => {
              const reason = await stopRun(project, epicId);
              if (reason === null) refresh();
              return reason;
            }
      }
      onSendNote={
        readOnly
          ? undefined
          : async (text) => {
              setFailure(null);
              const reason = await begin({ note: text });
              if (reason === null) followed();
              else setFailure(reason);
            }
      }
      onClose={onClose}
    />
  );
}
