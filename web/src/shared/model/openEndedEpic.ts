/**
 * The open-ended epics: buckets that sort stray work, not plans with an order. Their cards keep no
 * order, wait for no other card, and run one by one from the card itself. The server keeps the
 * same list in `src/domain/open_ended_epic.rs`.
 */
const OPEN_ENDED_EPICS: readonly string[] = ['BUG', 'ENHANCEMENT'];

/** Whether the epic `id` is open-ended: its cards run one by one. */
export function isOpenEndedEpic(id: string): boolean {
  return OPEN_ENDED_EPICS.includes(id);
}
