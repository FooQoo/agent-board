import type { ColumnName } from './contracts';

/**
 * The rules of the board's lanes, in one place: their order, which value names one, and the order
 * of the cards inside each. The PC board, the phone, and the data layer all read them from here.
 */

/** The lanes in board order, left to right. */
export const LANES = ['backlog', 'todo', 'doing', 'done'] as const satisfies readonly ColumnName[];

export function isLane(value: unknown): value is ColumnName {
  return LANES.includes(value as ColumnName);
}

/** What the order inside a lane reads of a card. */
export interface LanePlace {
  id: number;
  position: number;
}

/**
 * The order of two cards of `lane`: the lane's manual order (`position`), the newest first in Done,
 * so the card that reached Done last is on top. Equal positions fall back to the ID, the same way.
 */
export function compareInLane(lane: ColumnName, a: LanePlace, b: LanePlace): number {
  const ascending = a.position - b.position || a.id - b.id;
  return lane === 'done' ? -ascending : ascending;
}

/** The cards of each lane, each lane in its order. `place` reads the card out of an item. */
export function groupByLane<T>(
  items: readonly T[],
  laneOf: (item: T) => ColumnName,
  place: (item: T) => LanePlace,
): Record<ColumnName, T[]> {
  const groups: Record<ColumnName, T[]> = { backlog: [], todo: [], doing: [], done: [] };
  for (const item of items) groups[laneOf(item)].push(item);
  for (const lane of LANES) sortLane(lane, groups[lane], place, true);
  return groups;
}

/** The cards of one lane in its order; a new array unless `inPlace`. */
export function sortLane<T>(
  lane: ColumnName,
  items: T[],
  place: (item: T) => LanePlace,
  inPlace = false,
): T[] {
  const list = inPlace ? items : [...items];
  return list.sort((a, b) => compareInLane(lane, place(a), place(b)));
}
