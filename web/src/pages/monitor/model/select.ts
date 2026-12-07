import type { ColumnName } from '../../../shared/model/types';
import { groupByLane, LANES, sortLane } from '../../../shared/model/lanes';
import type { MonitorTask } from '../contracts';

const laneOf = ({ task }: MonitorTask) => task.taskStatus;
const placeOf = ({ task }: MonitorTask) => task;

/**
 * Each card once in its board lane, whoever owns it and whatever its run state, drafts included,
 * every lane in the board's order.
 */
export function selectMonitorTasks(
  tasks: readonly MonitorTask[],
): Record<ColumnName, MonitorTask[]> {
  return groupByLane(tasks, laneOf, placeOf);
}

/** Every lane's cards in the board's order (`compareInLane`), the lanes as they are given. */
export function orderLanes(
  lanes: Readonly<Record<ColumnName, readonly MonitorTask[]>>,
): Record<ColumnName, MonitorTask[]> {
  const ordered = { backlog: [], todo: [], doing: [], done: [] } as Record<
    ColumnName,
    MonitorTask[]
  >;
  for (const lane of LANES) ordered[lane] = sortLane(lane, [...lanes[lane]], placeOf, true);
  return ordered;
}
