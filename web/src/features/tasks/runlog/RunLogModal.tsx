import { useState } from 'react';
import type { ProjectId } from '../../../shared/api/contracts';
import { RunLogDialog } from './RunLogDialog';
import { useNoteSender } from './useNoteSender';
import { useIdleSend } from './useIdleSend';
import { useRunLog } from './useRunLog';
import { useTaskNotes } from './useTaskNotes';

/** A card's run log that follows the run it belongs to. */
export function RunLogModal({
  kind = 'dialog',
  projectId,
  taskId,
  title,
  workId,
  onClose,
  onStop,
}: {
  kind?: 'dialog' | 'sheet';
  projectId: ProjectId;
  taskId: number;
  title: string;
  /** An earlier run of the card; the latest run when absent. */
  workId?: number;
  onClose: () => void;
  /** Stops the run; resolves to `null` when it stopped, else the reason it did not. */
  onStop?: () => Promise<string | null>;
}) {
  // A note that resumes the card's saved session starts a new run; the log follows it.
  const [followKey, setFollowKey] = useState(0);
  const { log, status, error } = useRunLog(projectId, taskId, { workId, followKey });
  const delivered = log.events.reduce((n, event) => (event.kind === 'user_note' ? n + 1 : n), 0);
  const { notes, refresh } = useTaskNotes(projectId, taskId, {
    live: log.live,
    refreshKey: `${delivered}:${log.live}`,
  });
  const idleSend = useIdleSend(projectId, taskId, `${log.live}:${followKey}`);
  const sender = useNoteSender(projectId, taskId, {
    refresh,
    onSent: (outcome) => {
      if (outcome.resumedWorkId !== null) setFollowKey((n) => n + 1);
    },
  });
  return (
    <RunLogDialog
      kind={kind}
      projectId={projectId}
      taskId={taskId}
      idleSend={idleSend}
      title={title}
      log={log}
      status={status}
      error={error}
      notes={notes}
      locals={sender.locals}
      onRetryNote={(id) => void sender.retry(id)}
      onDiscardNote={sender.dismiss}
      onClose={onClose}
      onStop={onStop}
      onSendNote={sender.send}
    />
  );
}
