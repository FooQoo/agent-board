import type { ColumnName } from '../../../shared/model/types';
import { LANES } from '../../../shared/model/lanes';
import { type LaneCard, orderLanes } from './select';

export type Lanes<T extends LaneCard = LaneCard> = Record<ColumnName, T[]>;

/**
 * What the phone has saved but the last read of the project does not show yet. The lanes are drawn
 * with it on top, so a moved or archived card does not come back while the read is on its way.
 */
export interface LaneOverlay<T extends LaneCard = LaneCard> {
  /** Cards moved to another lane. */
  moved: ReadonlyMap<number, ColumnName>;
  /**
   * Moved cards whose save the server has accepted, each with the read the screen had at that
   * moment: the last read that may predate the save. A different read is newer and wins.
   */
  settled: ReadonlyMap<number, Lanes<T>>;
  /** Cards archived. */
  hidden: ReadonlySet<number>;
}

export const EMPTY_OVERLAY: LaneOverlay<never> = {
  moved: new Map(),
  settled: new Map(),
  hidden: new Set(),
};

/** The lanes as the person expects to see them: the read, with the saved changes on top. */
export function applyOverlay<T extends LaneCard>(
  lanes: Lanes<T>,
  overlay: LaneOverlay<T>,
  now: string,
): Lanes<T> {
  const { moved, hidden } = overlay;
  if (moved.size === 0 && hidden.size === 0) return lanes;
  const all = [...lanes.backlog, ...lanes.todo, ...lanes.doing, ...lanes.done];
  const next: Lanes<T> = { backlog: [], todo: [], doing: [], done: [] };
  for (const name of LANES) {
    next[name] = lanes[name].filter(
      (item) => !hidden.has(item.task.id) && !moved.has(item.task.id),
    );
  }
  for (const [id, target] of moved) {
    const item = all.find((entry) => entry.task.id === id);
    if (!item || hidden.has(id)) continue;
    if (item.task.taskStatus === target) {
      next[target].push(item);
      continue;
    }
    // A move puts the card at the end of its new lane, and it is no longer running. What the server
    // judged for the old lane (the run's reason, the order wait) is dropped until the next read. A
    // card that came from the Backlog to Todo is taken as not started; one that came back from
    // Doing or Done was started, so it offers no way back to the Backlog until the server says so.
    const end = Math.max(0, ...next[target].map((entry) => entry.task.position)) + 1;
    const { runState: _runState, waitingFor: _waitingFor, ...task } = item.task;
    next[target].push({
      ...item,
      task: {
        ...task,
        taskStatus: target,
        taskStatusChangedAt: now,
        agentStatus: 'idle',
        awaitingAnswer: false,
        position: end,
        canReturnToBacklog: target === 'todo' && item.task.taskStatus === 'backlog',
      },
    });
  }
  return orderLanes(next);
}

/**
 * Drops what a new read already shows. A move stays against any read while its save is in flight,
 * so a snapshot that predates the save does not bring the card back. Once the save is accepted, the
 * first read that is not the one seen then is newer and wins, whatever lane it shows (an agent may
 * have moved the card on); a read that shows the card in the target lane ends the move at any time.
 * An archive goes once the card is gone from the read.
 */
export function settleOverlay<T extends LaneCard>(
  lanes: Lanes<T>,
  overlay: LaneOverlay<T>,
): LaneOverlay<T> {
  const where = new Map<number, ColumnName>();
  for (const name of LANES) for (const item of lanes[name]) where.set(item.task.id, name);
  const moved = new Map(
    [...overlay.moved].filter(([id, target]) => {
      if (!where.has(id) || where.get(id) === target) return false;
      const seen = overlay.settled.get(id);
      return seen === undefined || seen === lanes;
    }),
  );
  const hidden = new Set([...overlay.hidden].filter((id) => where.has(id)));
  if (moved.size === overlay.moved.size && hidden.size === overlay.hidden.size) return overlay;
  const settled = new Map([...overlay.settled].filter(([id]) => moved.has(id)));
  return { moved, settled, hidden };
}
