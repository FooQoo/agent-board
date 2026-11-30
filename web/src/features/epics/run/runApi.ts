import { authHeaders } from '../../../shared/api/http';

/** Why an epic's run is not going on, or cannot start; `kind` is one of the codes the server sends. */
export interface RunStop {
  kind: string;
  taskId: number | null;
  message: string;
}

/** The run of an epic: one parent session that does its cards in order. */
export interface EpicRun {
  state: 'idle' | 'running' | 'stopped';
  stop: RunStop | null;
  /** The first card that is not done, while the run goes. */
  currentTaskId: number | null;
  remainingTaskIds: number[];
  /** The one agent the epic is assigned to. */
  agentId: string | null;
  /** The card whose run is the epic's parent session. */
  anchorTaskId: number | null;
  /** How the cards get done: one subagent for each card, or the simple version in one session. */
  mode: 'subagents' | 'sequential' | null;
  /** Why the epic runs card by card in one session instead of with subagents. */
  modeReason: string | null;
}

export const NO_RUN: EpicRun = {
  state: 'idle',
  stop: null,
  currentTaskId: null,
  remainingTaskIds: [],
  agentId: null,
  anchorTaskId: null,
  mode: null,
  modeReason: null,
};

const epicPath = (projectId: string, epicId: string) =>
  `/api/projects/${encodeURIComponent(projectId)}/epics/${encodeURIComponent(epicId)}`;

async function call(
  method: 'GET' | 'POST' | 'PUT',
  path: string,
  body?: unknown,
): Promise<{ run: EpicRun } | { error: string }> {
  try {
    const response = await fetch(path, {
      method,
      cache: 'no-store',
      headers: {
        Accept: 'application/json',
        ...(method === 'GET' ? {} : { 'Content-Type': 'application/json' }),
        ...authHeaders(),
      },
      body: method === 'GET' ? undefined : JSON.stringify(body ?? {}),
    });
    const parsed = (await response.json().catch(() => null)) as
      | (Partial<EpicRun> & { error?: { reason?: string } | string })
      | null;
    if (!response.ok || !parsed || typeof parsed.state !== 'string') {
      const error = parsed?.error;
      return { error: (typeof error === 'string' ? error : error?.reason) ?? '' };
    }
    return { run: { ...NO_RUN, ...parsed } as EpicRun };
  } catch {
    return { error: '' };
  }
}

export const fetchRun = (projectId: string, epicId: string) =>
  call('GET', `${epicPath(projectId, epicId)}/run`);

/** One press of "Run now": starts the run, or continues the stopped one's saved session. */
export const startRun = (projectId: string, epicId: string) =>
  call('POST', `${epicPath(projectId, epicId)}/run`);

/** Stops the parent session; pressing "Run now" again continues it. */
export const stopRun = (projectId: string, epicId: string) =>
  call('POST', `${epicPath(projectId, epicId)}/run/stop`);

/** Assigns the epic's one agent, or takes it away with `null`. */
export const setEpicAgent = (projectId: string, epicId: string, agentId: string | null) =>
  call('PUT', `${epicPath(projectId, epicId)}/agent`, { agentId });
