import type { Assignee, ColumnName, RunState, RunStateInfo } from './contracts';

/**
 * The one state a card shows, and how: its lane, its run state, or that it waits for an answer.
 * Every screen that shows a card's state (the PC board, the phone, the detail, and the card list of
 * Ask AI) takes it from `cardStatusOf`, and `StatusLabel` draws it.
 */
export interface CardStatus {
  /** What the state is about. */
  shows: 'lane' | 'run' | 'awaitingAnswer';
  /** The value shown: the lane, the run state, or `awaitingAnswer`. */
  value: ColumnName | RunState | 'awaitingAnswer';
  /** The dictionary key of the text. */
  labelKey: string;
  /** Why the card is in its run state, when the scheduler gave a reason worth showing. */
  reason?: RunStateInfo;
}

/** What the state reads of a card. A `TaskSummary` and a `Task` fit. */
export interface StatusSource {
  taskStatus: ColumnName;
  assignee?: Assignee;
  agentStatus?: RunState;
  awaitingAnswer?: boolean;
  runState?: RunStateInfo;
}

/** The reasons the card shows next to its run state; `not_run` says nothing a card does not. */
export function hasRunReason(info: RunStateInfo | undefined): info is RunStateInfo {
  return (
    info !== undefined &&
    info.source === 'scheduler' &&
    info.reason !== null &&
    info.reason !== 'not_run' &&
    info.reason !== 'awaiting_answer'
  );
}

export function laneStatus(lane: ColumnName): CardStatus {
  return { shows: 'lane', value: lane, labelKey: `column.${lane}` };
}

/** A run state, or the wait for an answer that shows over it, with the reason when there is one. */
export function runStatus(
  state: RunState,
  awaitingAnswer = false,
  runState?: RunStateInfo,
): CardStatus {
  if (awaitingAnswer)
    return {
      shows: 'awaitingAnswer',
      value: 'awaitingAnswer',
      labelKey: 'runState.awaitingAnswer',
    };
  const status: CardStatus = { shows: 'run', value: state, labelKey: `runState.${state}` };
  if (hasRunReason(runState)) status.reason = runState;
  return status;
}

/**
 * The state of a card. A card that waits for an answer says so, whoever owns it and in any lane.
 * Otherwise an AI card in Doing shows its run state, and so does a queued AI card in Todo, which
 * then says why it waits. Every other card shows its lane.
 */
export function cardStatusOf(task: StatusSource): CardStatus {
  if (task.awaitingAnswer) return runStatus(task.agentStatus ?? 'idle', true);
  // A source that does not say who owns the card (a picker row of a test) counts as an AI card.
  const ai = task.assignee !== 'human';
  const queued = task.taskStatus === 'todo' && hasRunReason(task.runState);
  if (ai && (task.taskStatus === 'doing' || queued))
    return runStatus(task.agentStatus ?? 'idle', false, task.runState);
  return laneStatus(task.taskStatus);
}

/** Whether a card shows its run state or the wait for an answer, rather than its lane. */
export function showsRunState(task: StatusSource): boolean {
  return cardStatusOf(task).shows !== 'lane';
}
