import type { EpicTaskCounts } from '../../../shared/api/contracts';

/**
 * An epic is complete when it has cards and every one of them is Done or archived. Nothing is
 * stored: the answer follows from the counts, so a card that comes back or a new card reopens it.
 */
export function isEpicComplete(counts: EpicTaskCounts | undefined): boolean {
  return counts !== undefined && counts.total > 0 && counts.done + counts.archived === counts.total;
}
