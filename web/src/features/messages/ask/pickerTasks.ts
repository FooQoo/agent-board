import type { AssignedAgent, Assignee, ColumnName, RunState } from '../../../shared/api/contracts';

/** What the card picker needs of a task. A `TaskSummary` fits. */
export interface PickerTask {
  id: number;
  title: string;
  taskStatus: ColumnName;
  taskStatusChangedAt?: string;
  /** The agent the card is assigned to; a card with no agent shows no avatar. */
  assignedAgent?: AssignedAgent;
  /** Who the card is for; a card with no agent is named by it, as the board names it. */
  assignee?: Assignee;
  /** Read only for a Doing card. */
  agentStatus?: RunState;
  /** The card waits on an open question; it shows over the run state. */
  awaitingAnswer?: boolean;
  /** The open questions the card waits on (`Q-<n>`). */
  openQuestionIds?: readonly string[];
}

/**
 * The state a card shows in the picker: its lane for Backlog, Todo and Done, and for a Doing card
 * only the agent status (never the lane).
 */
export type CardState =
  | 'backlog'
  | 'todo'
  | 'done'
  | 'running'
  | 'paused'
  | 'awaitingAnswer'
  | 'idle';

export function cardStateOf(task: PickerTask): CardState {
  if (task.taskStatus !== 'doing') return task.taskStatus;
  if (task.awaitingAnswer) return 'awaitingAnswer';
  return task.agentStatus ?? 'idle';
}

/** A Done card is listed but cannot take a request. */
export const isPickable = (task: PickerTask): boolean => task.taskStatus !== 'done';

/** The dictionary key of a state: the lane name or the run state. */
export function stateKey(state: CardState): string {
  return state === 'backlog' || state === 'todo' || state === 'done'
    ? `column.${state}`
    : `runState.${state}`;
}

/** The open question a request would answer: the one with the lowest number, as the server picks it. */
export function firstOpenQuestionId(task: PickerTask): string | null {
  const number = (id: string) => Number(id.replace(/\D/g, ''));
  const ids = [...(task.openQuestionIds ?? [])].sort((a, b) => number(a) - number(b));
  return ids[0] ?? null;
}

const LANE_ORDER: Record<ColumnName, number> = {
  doing: 0,
  todo: 1,
  backlog: 2,
  done: 3,
};

/** Active work first, then what is waiting (Todo, then the Backlog), then what is done; the most recently moved first. */
export function orderPickerTasks(tasks: readonly PickerTask[]): PickerTask[] {
  return [...tasks].sort(
    (a, b) =>
      LANE_ORDER[a.taskStatus] - LANE_ORDER[b.taskStatus] ||
      (b.taskStatusChangedAt ?? '').localeCompare(a.taskStatusChangedAt ?? '') ||
      b.id - a.id,
  );
}

/** Whether a task matches what was typed: the start of its number (with or without `#`), or a word of its title. */
export function matchesPickerQuery(task: PickerTask, query: string): boolean {
  const q = query.trim().replace(/^#/, '').toLowerCase();
  if (q === '') return true;
  return String(task.id).startsWith(q) || task.title.toLowerCase().includes(q);
}
