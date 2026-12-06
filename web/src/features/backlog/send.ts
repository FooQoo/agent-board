import type { ProjectId, Task, TaskSummary } from '../../shared/api/contracts';
import { projectPath } from '../../shared/api/http';
import { postTask } from '../../shared/api/write';
import { WriteError } from '../../shared/api/writeErrors';
import type { MovedEpics } from './epicSelection';

/** The lanes a person can drop a Backlog card on. */
export type BacklogTarget = 'todo' | 'doing' | 'done';

/**
 * Sends one Backlog card to Todo, as a person, or moves it to Doing or Done. Only that card goes:
 * the other Backlog cards of its epic stay. `ack` confirms the warning about open questions.
 */
export function sendTask(
  projectId: ProjectId,
  id: number,
  ack: boolean,
  to: BacklogTarget = 'todo',
) {
  const base = `${projectPath(projectId)}/tasks/${id}`;
  return to === 'todo'
    ? postTask<{ task: Task; changed: boolean; sent: number[] }>(`${base}/send`, { ack })
    : postTask<{ task: Task; changed: boolean }>(`${base}/move`, {
        taskStatus: to,
        fromStatus: 'backlog',
        ack,
      });
}

/** What a send to Todo moved: every card (the asked ones and the rest of their epics) and the count per epic. */
export interface SentCards {
  sent: number[];
  epics: { epicId: string; count: number }[];
}

/**
 * Sends Backlog cards to Todo as a person, in one request and one save. The server brings the other
 * Backlog cards of each card's epic along and answers every card that moved.
 */
export function sendCards(projectId: ProjectId, ids: readonly number[], ack: boolean) {
  return postTask<SentCards & { changed: boolean }>(`${projectPath(projectId)}/tasks/send`, {
    taskIds: [...ids],
    ack,
  });
}

/** What the screen says about a send that went to Todo, or `null` when it moved no epic. */
export function movedOf(answer: SentCards): MovedEpics | null {
  return answer.epics.length > 0 ? { total: answer.sent.length, epics: answer.epics } : null;
}

/** Sends the Backlog cards of an epic to Todo in one save. */
export function sendEpic(projectId: ProjectId, epicId: string, ack: boolean, taskIds?: number[]) {
  return postTask<{ sent: number[]; changed: boolean }>(
    `${projectPath(projectId)}/epics/${encodeURIComponent(epicId)}/send`,
    taskIds ? { taskIds, ack } : { ack },
  );
}

/** The refusal of a failed write as an outcome field; nothing for a failure the server did not explain. */
function refusalOf(cause: unknown): { refusal?: string } {
  return cause instanceof WriteError && cause.code ? { refusal: cause.code } : {};
}

export interface SendOutcome {
  sent: number[];
  failed: number[];
  /** The error code of the refusal that stopped the cards, when the server gave one. */
  refusal?: string;
  /** What moved to Todo by epic, for the toast; `null` when no epic took part or the send was not to Todo. */
  moved?: MovedEpics | null;
}

/**
 * Sends the cards. To Todo it is one request and one save, with the rest of each card's epic. A move
 * to Doing or Done is made one card after another: the ones that went are reported with the ones
 * that did not.
 */
export async function sendTasks(
  projectId: ProjectId,
  ids: readonly number[],
  ack: boolean,
  to: BacklogTarget = 'todo',
): Promise<SendOutcome> {
  if (to === 'todo') {
    try {
      const answer = await sendCards(projectId, ids, ack);
      // A card that had already left the Backlog changes nothing and counts as sent.
      return {
        sent: answer.sent.length > 0 ? answer.sent : [...ids],
        failed: [],
        moved: movedOf(answer),
      };
    } catch (cause) {
      return { sent: [], failed: [...ids], ...refusalOf(cause) };
    }
  }
  const outcome: SendOutcome = { sent: [], failed: [] };
  for (const id of ids) {
    try {
      await sendTask(projectId, id, ack, to);
      outcome.sent.push(id);
    } catch (cause) {
      outcome.failed.push(id);
      outcome.refusal ??= refusalOf(cause).refusal;
    }
  }
  return outcome;
}

/** Sends cards of one epic with the epic route: all of them in one save, or none. */
export async function sendEpicTasks(
  projectId: ProjectId,
  epicId: string,
  ids: readonly number[],
  ack: boolean,
): Promise<SendOutcome> {
  try {
    const { sent } = await sendEpic(projectId, epicId, ack, [...ids]);
    return { sent, failed: ids.filter((id) => !sent.includes(id)) };
  } catch (cause) {
    return { sent: [], failed: [...ids], ...refusalOf(cause) };
  }
}

/** The cards among `ids` that still have an open question: sending them needs a confirmation. */
export function withOpenQuestions(tasks: readonly TaskSummary[], ids: readonly number[]) {
  return tasks.filter((task) => ids.includes(task.id) && (task.openQuestionIds?.length ?? 0) > 0);
}
