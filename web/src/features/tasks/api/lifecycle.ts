import type { TFunction } from 'i18next';
import type { ColumnName, ProjectId, Task } from '../../../shared/model/types';
import { HttpError } from '../../../shared/api/errors';
import { projectPath, request } from '../../../shared/api/http';
import { postEmpty, postTask } from '../../../shared/api/write';
import { isLane } from '../../../shared/model/lanes';

export function archiveTask(projectId: ProjectId, id: number) {
  return postEmpty(`${projectPath(projectId)}/tasks/${id}/archive`);
}

export function restoreTask(projectId: ProjectId, id: number) {
  return postEmpty(`${projectPath(projectId)}/tasks/${id}/restore`);
}

export async function archiveDone(projectId: ProjectId, ids: readonly number[]) {
  return postTask<{ tasks: Task[]; archivedCount: number }>(
    `${projectPath(projectId)}/tasks/archive-done`,
    { ids },
  );
}

/**
 * - `deleted`: the server answered 204.
 * - `not_found`: the card is already gone (404 `task_not_found`). A 404 for the project, or one
 *   without that code, is `failed`: nothing says the card went.
 * - `failed`: anything else, including network errors.
 */
export type DeleteResult = 'deleted' | 'not_found' | 'failed';

export async function deleteTask(projectId: ProjectId, id: number): Promise<DeleteResult> {
  try {
    await request(`${projectPath(projectId)}/tasks/${id}`, { method: 'DELETE' });
    return 'deleted';
  } catch (cause) {
    return cause instanceof HttpError && cause.status === 404 && cause.code === 'task_not_found'
      ? 'not_found'
      : 'failed';
  }
}

/** The task left the status the move started from; `current` is where it is now. */
export class TaskStatusChangedError extends HttpError {
  constructor(
    message: string,
    readonly current: ColumnName,
    source?: HttpError,
  ) {
    super(message, source?.status ?? 409, source?.code ?? 'task_status_changed', {
      reason: source?.reason,
      detail: source?.detail,
      body: source?.body,
      cause: source,
    });
  }
}

/**
 * Moves a task as a person. No reason is sent, so the server writes the history entry from the
 * move. `fromStatus` is the status the page showed: a task that has moved on since is refused,
 * nothing is written, and `TaskStatusChangedError` names its current status.
 */
export async function moveTask(
  projectId: ProjectId,
  id: number,
  taskStatus: ColumnName,
  fromStatus: ColumnName,
) {
  try {
    return await postTask<{ task: Task; changed: boolean }>(
      `${projectPath(projectId)}/tasks/${id}/move`,
      { taskStatus, fromStatus },
    );
  } catch (cause) {
    const current = (cause instanceof HttpError ? cause.body : null) as {
      currentStatus?: unknown;
    } | null;
    if (
      cause instanceof HttpError &&
      cause.code === 'task_status_changed' &&
      isLane(current?.currentStatus)
    )
      throw new TaskStatusChangedError(cause.message, current?.currentStatus as ColumnName, cause);
    throw cause;
  }
}

/** Puts a card just before `beforeId` in its lane, or at the end of the lane when `beforeId` is null. */
export async function reorderTask(projectId: ProjectId, id: number, beforeId: number | null) {
  return postTask<{ task: Task; changed: boolean }>(
    `${projectPath(projectId)}/tasks/${id}/reorder`,
    { beforeId },
  );
}

/**
 * The notice for a move that did not happen. A task that moved on says where it is now; a refusal
 * from the server (an AI actor, or a card that has been started) shows the server's own reason. A
 * server failure (5xx) is not a refusal, so it gets the generic notice.
 */
export function moveFailureNotice(cause: unknown, t: TFunction) {
  if (cause instanceof TaskStatusChangedError)
    return t('moveNotice.statusChanged', { status: t(`column.${cause.current}`) });
  if (cause instanceof HttpError && cause.code === 'acceptance_required')
    return t('moveNotice.acceptanceRequired');
  if (cause instanceof HttpError && cause.status < 500 && cause.message)
    return t('moveNotice.refused', { reason: cause.message });
  return t('moveNotice.failed');
}
