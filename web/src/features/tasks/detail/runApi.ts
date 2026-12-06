import { refusalOf } from '../../../shared/api/errors';
import { getJson, projectPath, writeJson } from '../../../shared/api/http';

export interface AgentLimit {
  name: string;
  limit: number;
}

/** Whether a board run is on: waiting for its session (`queued`) or in one (`running`). */
export function isRunActive(state: string | undefined): state is 'queued' | 'running' {
  return state === 'queued' || state === 'running';
}

export interface BoardRun {
  agentLimit?: AgentLimit;
  state: 'none' | 'queued' | 'running' | 'ended';
  workId: number | null;
  /**
   * The card belongs to a planned epic and its latest run was one a person explicitly had started
   * alone (`orchestrate run --force`): its own log continues that run, not the epic's.
   */
  forced?: boolean;
  endedAt: number | null;
  exitCode: number | null;
  deniedTools: string[];
  /** The card has a saved session to resume, which only the run log offers. */
  savedSession?: boolean;
  /** The card before this one in its epic that is not done, which keeps it from running yet. */
  orderBlockedBy?: number | null;
}

export const NO_RUN: BoardRun = {
  state: 'none',
  workId: null,
  endedAt: null,
  exitCode: null,
  deniedTools: [],
};

/**
 * Whether the card has never run from the board and nothing holds it back: no run, no saved session
 * to resume, and no earlier card of its epic's order to wait for.
 */
export function neverRan(run: BoardRun): boolean {
  return (
    run.state === 'none' &&
    run.workId === null &&
    run.savedSession !== true &&
    (run.orderBlockedBy ?? null) === null
  );
}

/** Whether the card has any run recorded from the board, so its execution log can be opened. */
export function hasCardRun(run: BoardRun): boolean {
  return run.state !== 'none' || run.workId !== null;
}

export const runPath = (projectId: string, taskId: number) =>
  `${projectPath(projectId)}/tasks/${taskId}/run`;

/** The answer of the run route, or the same object in the card's Detail, as a `BoardRun`. */
export function toBoardRun(body: Partial<BoardRun>): BoardRun {
  return { ...NO_RUN, ...body, deniedTools: body.deniedTools ?? [] } as BoardRun;
}

/** The raw answer of a run route (`…/run`, or an epic's `…/run/summary`). */
export function readRun<T extends { state?: unknown }>(path: string): Promise<T | undefined> {
  return getJson<T | undefined>(path);
}

/** The latest run started from the board for the task, or `null` when the answer is unreadable. */
export async function fetchBoardRun(projectId: string, taskId: number): Promise<BoardRun | null> {
  try {
    const body = await readRun<Partial<BoardRun>>(runPath(projectId, taskId));
    if (!body || typeof body.state !== 'string') return null;
    return toBoardRun(body);
  } catch {
    return null;
  }
}

/**
 * Starts the task's agent now: the one start of the "Run now" button, also used by the question
 * that follows a move. With `ignoreOrder` a person runs the card before the cards that come first in
 * its epic; the server records it in the card's history. With `agentId` another agent runs the
 * card this time: it starts a new session with the earlier run logs. Resolves to `null` when the
 * start was accepted, else the server's reason (or an empty string when it gave none).
 */
export async function startBoardRun(
  projectId: string,
  taskId: number,
  options: { ignoreOrder?: boolean; agentId?: string } = {},
): Promise<string | null> {
  return refusalOf(
    writeJson('POST', runPath(projectId, taskId), {
      ...(options.ignoreOrder ? { ignoreOrder: true } : {}),
      ...(options.agentId ? { agentId: options.agentId } : {}),
    }),
  );
}

/**
 * Stops the card's active run: `POST …/run/stop`. Resolves to `null` when the call was accepted
 * (also when no run was left to stop), else the server's reason, or an empty string when it
 * gave none.
 */
export async function stopBoardRun(projectId: string, taskId: number): Promise<string | null> {
  return refusalOf(writeJson('POST', `${runPath(projectId, taskId)}/stop`));
}
