import type { ColumnName } from './types';

/**
 * The state a card shows: its lane.
 * Every screen that shows a card's state (the PC board, the phone and the detail) takes it from
 * `cardStatusOf`, and `StatusLabel` draws it.
 */
export interface CardStatus {
  /** The lane shown. */
  value: ColumnName;
  /** The dictionary key of the text. */
  labelKey: string;
}

/** What the state reads of a card. A `TaskSummary` and a `Task` fit. */
export interface StatusSource {
  taskStatus: ColumnName;
}

export function laneStatus(lane: ColumnName): CardStatus {
  return { value: lane, labelKey: `column.${lane}` };
}

/** The state of a card: its lane. */
export function cardStatusOf(task: StatusSource): CardStatus {
  return laneStatus(task.taskStatus);
}
