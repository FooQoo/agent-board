import type { ColumnName, TaskSummary } from '../../../shared/api/contracts';
import { groupByLane } from '../../../shared/api/lanes';

/** Groups cards by lane, each lane in the board's order (`compareInLane`). */
export function groupTasks<T extends TaskSummary>(tasks: T[]): Record<ColumnName, T[]> {
  return groupByLane(
    tasks,
    (task) => task.taskStatus,
    (task) => task,
  );
}

export function findTask<T extends { id: number }>(tasks: T[], id: number | null): T | null {
  if (id === null) return null;
  return tasks.find((task) => task.id === id) ?? null;
}

/** Keeps the selection while the card exists; clears it once the card is gone. */
export function nextSelection(tasks: { id: number }[], selectedId: number | null): number | null {
  return findTask(tasks, selectedId) ? selectedId : null;
}
