import type { TFunction } from 'i18next';
import { authHeaders } from './http';

/** Why an epic's run is not going on, or cannot start; `kind` is one of the codes the server sends. */
export interface RunStop {
  kind: string;
  taskId: number | null;
  message: string;
}

/** The run of an epic: one session that does its cards, which belongs to the epic. */
export interface EpicRun {
  state: 'idle' | 'running' | 'stopped';
  stop: RunStop | null;
  /** The first card that is not done, while the run goes. */
  currentTaskId: number | null;
  remainingTaskIds: number[];
  /** Whether the epic has run: its log can be opened, and a stopped run continues in it. */
  hasRun: boolean;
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
  hasRun: false,
  mode: null,
  modeReason: null,
};

/** The one line that says where the run stands, or why it is not going on. */
export function runNote(run: EpicRun, t: TFunction): string | null {
  if (run.state === 'running') {
    return run.currentTaskId === null
      ? t('epic.runWorking')
      : t('epic.runRunning', { id: run.currentTaskId });
  }
  const stop = run.stop;
  if (stop === null) {
    return run.mode === 'sequential'
      ? t('epic.runSequential', { reason: run.modeReason ?? '' })
      : null;
  }
  return t(`epic.runStopped.${stop.kind}`, {
    id: stop.taskId ?? '',
    defaultValue: stop.message,
  });
}

/** Whether the run cannot start: nothing is left, or the epic has no agent that can run it. */
export function cannotStart(run: EpicRun): boolean {
  return (
    run.state !== 'running' && (run.stop?.kind === 'nothing_left' || run.stop?.kind === 'no_agent')
  );
}

const epicPath = (projectId: string, epicId: string) =>
  `/api/projects/${encodeURIComponent(projectId)}/epics/${encodeURIComponent(epicId)}`;

async function call(
  method: 'GET' | 'POST',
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

/**
 * One press of "Run epic" on a card: starts the run of the card's epic, or continues the stopped
 * one. `agentId` is the agent a person chose when it is not the epic's own, and `note` a message
 * for the agent.
 */
export const startRun = (
  projectId: string,
  epicId: string,
  options: { agentId?: string; note?: string } = {},
) =>
  call('POST', `${epicPath(projectId, epicId)}/run`, {
    ...(options.agentId ? { agentId: options.agentId } : {}),
    ...(options.note ? { note: options.note } : {}),
  });

/** Stops the epic's run: `POST …/epics/{id}/run/stop`; resolves to `null` when it stopped, else the reason. */
export async function stopRun(projectId: string, epicId: string): Promise<string | null> {
  const result = await call('POST', `${epicPath(projectId, epicId)}/run/stop`);
  return 'error' in result ? result.error : null;
}
