import type { TFunction } from 'i18next';
import { reasonOf } from '../../shared/api/errors';
import { getJson, projectPath, writeJson } from '../../shared/api/http';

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
}

export const NO_RUN: EpicRun = {
  state: 'idle',
  stop: null,
  currentTaskId: null,
  remainingTaskIds: [],
  hasRun: false,
};

/** The one line that says where the run stands, or why it is not going on. */
export function runNote(run: EpicRun, t: TFunction): string | null {
  if (run.state === 'running') {
    return run.currentTaskId === null
      ? t('epic.runWorking')
      : t('epic.runRunning', { id: run.currentTaskId });
  }
  const stop = run.stop;
  if (stop === null) return null;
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

/** The answer of the epic's run route, or the same object in a card's Detail, as an `EpicRun`. */
export const toEpicRun = (body: Partial<EpicRun>): EpicRun => ({ ...NO_RUN, ...body }) as EpicRun;

const epicPath = (projectId: string, epicId: string) =>
  `${projectPath(projectId)}/epics/${encodeURIComponent(epicId)}`;

/** The run an answer holds, or the reason it does not (an empty string when it gave none). */
async function runOf(
  answer: Promise<Partial<EpicRun> | undefined>,
): Promise<{ run: EpicRun } | { error: string }> {
  try {
    const parsed = await answer;
    if (!parsed || typeof parsed.state !== 'string') return { error: '' };
    return { run: toEpicRun(parsed) };
  } catch (cause) {
    return { error: reasonOf(cause) };
  }
}

export const fetchRun = (projectId: string, epicId: string) =>
  runOf(getJson<Partial<EpicRun>>(`${epicPath(projectId, epicId)}/run`));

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
  runOf(
    writeJson<Partial<EpicRun>>('POST', `${epicPath(projectId, epicId)}/run`, {
      ...(options.agentId ? { agentId: options.agentId } : {}),
      ...(options.note ? { note: options.note } : {}),
    }),
  );

/** Stops the epic's run: `POST …/epics/{id}/run/stop`; resolves to `null` when it stopped, else the reason. */
export async function stopRun(projectId: string, epicId: string): Promise<string | null> {
  const result = await runOf(
    writeJson<Partial<EpicRun>>('POST', `${epicPath(projectId, epicId)}/run/stop`, {}),
  );
  return 'error' in result ? result.error : null;
}
