import type { TaskSummary } from '../../shared/model/types.ts';
import { isOpenEndedEpic } from '../../shared/model/openEndedEpic.ts';

/** What the order reads of a card. */
type OrderCard = Pick<TaskSummary, 'id' | 'position' | 'taskStatus' | 'epic'>;

/** The part of an epic the order needs: its waves, unless they cannot be read. */
export interface EpicOrder {
  id: string;
  waves: readonly (readonly number[])[];
  wavesError?: boolean;
}

/**
 * The waves of an epic in order, as the server judges them: cards that no wave names follow, one
 * each, in board order.
 */
function orderedWaves(
  epic: EpicOrder,
  members: readonly Pick<TaskSummary, 'id' | 'position'>[],
): number[][] {
  const waves = epic.wavesError ? [] : epic.waves.map((wave) => [...wave]);
  const named = new Set(waves.flat());
  const rest = [...members]
    .filter((task) => !named.has(task.id))
    .sort((a, b) => a.position - b.position || a.id - b.id);
  return [...waves, ...rest.map((task) => [task.id])];
}

/**
 * For every Todo card of an epic that cannot run yet, the card before it that is not done: the
 * first card of the waves before its own. Cards that are not in the Summary (archived) hold
 * nothing back. The sample-data server sends it in its Summary as the real server does
 * (`order_blockers` in `src/server/epic_order.rs`).
 */
export function waitingForByTask(
  tasks: readonly OrderCard[],
  epics: readonly EpicOrder[],
): Map<number, number> {
  const result = new Map<number, number>();
  const byId = new Map(tasks.map((task) => [task.id, task]));
  for (const epic of epics) {
    // The cards of an open-ended epic keep no order, so none of them waits.
    if (isOpenEndedEpic(epic.id)) continue;
    const members = tasks.filter((task) => task.epic?.id === epic.id);
    const waves = orderedWaves(epic, members);
    waves.forEach((wave, at) => {
      const earlier = waves.slice(0, at).flat();
      const blocker = earlier.find((id) => {
        const card = byId.get(id);
        return card !== undefined && card.taskStatus !== 'done';
      });
      if (blocker === undefined) return;
      for (const id of wave) {
        const card = byId.get(id);
        if (card?.taskStatus === 'todo' && card.epic?.id === epic.id) result.set(id, blocker);
      }
    });
  }
  return result;
}
