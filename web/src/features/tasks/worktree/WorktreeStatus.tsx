import { useCallback, useEffect, useState } from 'react';
import type { TaskSummary } from '../../../shared/api/contracts';
import { type BoardRun, NO_RUN, fetchBoardRun } from '../detail/runApi';
import { WorktreeRemoveConfirm } from './WorktreeRemoveConfirm';
import { WorktreeStatusView, hasWorktreeLine } from './WorktreeStatusView';
import {
  type WorktreeInspection,
  type WorktreeRow,
  fetchWorktree,
  removeWorktree,
} from './worktreeApi';

const POLL_MS = 3000;

/** The card's worktree and run, refreshed while a run is queued or running or a worktree is busy. */
function useWorktreeView(projectId: string | null, taskId: number, enabled: boolean) {
  const [row, setRow] = useState<WorktreeRow | null>(null);
  const [run, setRun] = useState<BoardRun>(NO_RUN);
  const refresh = useCallback(async () => {
    if (!projectId) return;
    const [view, next] = await Promise.all([
      fetchWorktree(projectId, taskId),
      fetchBoardRun(projectId, taskId).catch(() => null),
    ]);
    if (view) setRow(view.worktree);
    if (next) setRun(next);
  }, [projectId, taskId]);
  useEffect(() => {
    if (enabled) void refresh();
  }, [enabled, refresh]);
  const busy =
    run.state === 'queued' ||
    run.state === 'running' ||
    row?.state === 'creating' ||
    row?.state === 'in_use';
  useEffect(() => {
    if (!enabled || !busy) return;
    const timer = setInterval(() => void refresh(), POLL_MS);
    return () => clearInterval(timer);
  }, [enabled, busy, refresh]);
  return { row, run, refresh };
}

/**
 * The worktree line of a card's detail: where its run works, whether it runs in parallel, a wait
 * for a session slot, and the removal of a worktree that no run holds. It says nothing for a card
 * that never ran from the board.
 */
export function WorktreeStatus({
  projectId,
  task,
  compact = false,
}: {
  projectId: string | null;
  task: Pick<TaskSummary, 'id' | 'title' | 'assignee' | 'draft'>;
  compact?: boolean;
}) {
  const enabled = projectId !== null && task.assignee === 'ai' && task.draft === null;
  const { row, run, refresh } = useWorktreeView(projectId, task.id, enabled);
  const [inspection, setInspection] = useState<WorktreeInspection | null>(null);
  const [removing, setRemoving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const waitingForSlot = run.state === 'queued';
  if (!enabled || !projectId || !hasWorktreeLine(row, waitingForSlot)) return null;

  const open = async () => {
    setError(null);
    const view = await fetchWorktree(projectId, task.id);
    setInspection(view?.inspection ?? { changes: [], unpublishedCommits: [] });
  };
  const confirm = async () => {
    setRemoving(true);
    const failure = await removeWorktree(projectId, task.id, (inspection?.changes.length ?? 0) > 0);
    setRemoving(false);
    if (failure === null) {
      setInspection(null);
      await refresh();
    } else {
      setError(failure);
    }
  };

  return (
    <>
      <WorktreeStatusView
        row={row}
        waitingForSlot={waitingForSlot}
        removing={removing}
        compact={compact}
        onRemove={() => void open()}
      />
      {inspection && row && (
        <WorktreeRemoveConfirm
          kind={compact ? 'sheet' : 'dialog'}
          task={task}
          branch={row.branch}
          inspection={inspection}
          busy={removing}
          error={error}
          onConfirm={() => void confirm()}
          onCancel={() => setInspection(null)}
        />
      )}
    </>
  );
}
