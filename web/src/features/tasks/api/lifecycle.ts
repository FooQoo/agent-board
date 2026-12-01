import type { TFunction } from 'i18next';
import { i18n } from '../../../shared/i18n';
import type { ColumnName, ProjectId, Task } from '../../../shared/api/contracts';
import { projectPath, authHeaders } from '../../../shared/api/http';
import { postEmpty, postTask } from '../../../shared/api/write';
import { WriteError } from '../../../shared/api/writeErrors';
import { headerName } from '../../../shared/brand';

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
 * - `not_found`: the card is already gone (404).
 * - `failed`: anything else, including network errors.
 */
export type DeleteResult = 'deleted' | 'not_found' | 'failed';

export async function deleteTask(projectId: ProjectId, id: number): Promise<DeleteResult> {
  try {
    const response = await fetch(`${projectPath(projectId)}/tasks/${id}`, {
      method: 'DELETE',
      headers: {
        ...authHeaders(),
        [headerName('language')]: i18n.resolvedLanguage === 'ja' ? 'ja' : 'en',
      },
    });
    if (response.status === 204) return 'deleted';
    if (response.status === 404) return 'not_found';
    return 'failed';
  } catch {
    return 'failed';
  }
}

/** The task left the status the move started from; `current` is where it is now. */
export class TaskStatusChangedError extends Error {
  constructor(
    message: string,
    readonly current: ColumnName,
  ) {
    super(message);
  }
}

const COLUMNS: readonly ColumnName[] = ['backlog', 'todo', 'doing', 'done'];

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
    const current = (cause instanceof WriteError ? cause.body : null) as {
      currentStatus?: unknown;
    } | null;
    if (
      cause instanceof WriteError &&
      cause.code === 'task_status_changed' &&
      COLUMNS.includes(current?.currentStatus as ColumnName)
    )
      throw new TaskStatusChangedError(cause.message, current?.currentStatus as ColumnName);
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
  if (cause instanceof WriteError && cause.code === 'acceptance_required')
    return t('moveNotice.acceptanceRequired');
  if (cause instanceof WriteError && cause.status < 500 && cause.message)
    return t('moveNotice.refused', { reason: cause.message });
  return t('moveNotice.failed');
}
