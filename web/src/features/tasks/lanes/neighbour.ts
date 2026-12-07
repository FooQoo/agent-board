import { LANES } from '../../../shared/model/lanes';
import type { ColumnName } from '../../../shared/model/types';

export type Direction = -1 | 1;

export function laneIndex(lane: ColumnName): number {
  return LANES.indexOf(lane);
}

/** The lane next to `lane` in `direction` (1 is right), or null at the end of the row. */
export function neighbourLane(lane: ColumnName, direction: Direction): ColumnName | null {
  return LANES[laneIndex(lane) + direction] ?? null;
}
