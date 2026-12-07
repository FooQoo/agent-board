import type { ColumnName, TaskSummary } from '../../../shared/model/types';
import { groupByLane, LANES, sortLane } from '../../../shared/model/lanes';

/** What the lanes read of a card: the task as the Summary gives it, whoever else the screen adds. */
export interface LaneCard {
  task: TaskSummary;
}

const laneOf = ({ task }: LaneCard) => task.taskStatus;
const placeOf = ({ task }: LaneCard) => task;

/**
 * Each card once in its board lane, whoever owns it and whatever its run state, drafts included,
 * every lane in the board's order.
 */
export function selectMonitorTasks<T extends LaneCard>(
  tasks: readonly T[],
): Record<ColumnName, T[]> {
  return groupByLane(tasks, laneOf, placeOf);
}

/** Every lane's cards in the board's order (`compareInLane`), the lanes as they are given. */
export function orderLanes<T extends LaneCard>(
  lanes: Readonly<Record<ColumnName, readonly T[]>>,
): Record<ColumnName, T[]> {
  const ordered = { backlog: [], todo: [], doing: [], done: [] } as Record<ColumnName, T[]>;
  for (const lane of LANES) ordered[lane] = sortLane(lane, [...lanes[lane]], placeOf, true);
  return ordered;
}
