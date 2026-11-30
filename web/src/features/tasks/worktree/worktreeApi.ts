import { authHeaders } from '../../../shared/api/http';

export type WorktreeState =
  | 'creating'
  | 'ready'
  | 'in_use'
  | 'retained'
  | 'removing'
  | 'removed'
  | 'failed';

/** A card's workspace: its own git worktree, or the project folder it shares. */
export interface WorktreeRow {
  projectId: string;
  taskId: number;
  path: string;
  branch: string;
  baseRef: string;
  mode: 'worktree' | 'shared';
  state: WorktreeState;
  /** Why the card shares the project folder, or why a worktree is kept or failed. */
  reason: string;
  /** Unix seconds when a retained worktree is removed; `null` for no end date. */
  retainedUntil: number | null;
}

/** What removing a worktree would lose. */
export interface WorktreeInspection {
  /** Lines of `git status --porcelain`. */
  changes: string[];
  unpublishedCommits: string[];
}

export interface WorktreeView {
  worktree: WorktreeRow | null;
  inspection: WorktreeInspection | null;
}

const base = (projectId: string, taskId: number) =>
  `/api/projects/${encodeURIComponent(projectId)}/tasks/${taskId}/worktree`;

/** The card's worktree and what removing it would lose; `null` when the answer is unreadable. */
export async function fetchWorktree(
  projectId: string,
  taskId: number,
): Promise<WorktreeView | null> {
  try {
    const response = await fetch(base(projectId, taskId), {
      cache: 'no-store',
      headers: { Accept: 'application/json', ...authHeaders() },
    });
    const body = (await response.json().catch(() => null)) as Partial<WorktreeView> | null;
    if (!response.ok || !body || !('worktree' in body)) return null;
    return { worktree: body.worktree ?? null, inspection: body.inspection ?? null };
  } catch {
    return null;
  }
}

/**
 * Removes the card's worktree. Without `discardChanges` the server refuses a worktree that holds
 * unsaved work; with it a person who has seen the list discards the uncommitted changes (commits
 * that are not published stay on the branch). Resolves to `null` on success, else the server's
 * reason, or an empty string when it gave none.
 */
export async function removeWorktree(
  projectId: string,
  taskId: number,
  discardChanges: boolean,
): Promise<string | null> {
  try {
    const response = await fetch(`${base(projectId, taskId)}/remove`, {
      method: 'POST',
      cache: 'no-store',
      headers: {
        Accept: 'application/json',
        'Content-Type': 'application/json',
        ...authHeaders(),
      },
      body: JSON.stringify({ discardChanges }),
    });
    if (response.ok) return null;
    const body = (await response.json().catch(() => null)) as { error?: string } | null;
    return body?.error ?? '';
  } catch {
    return '';
  }
}
