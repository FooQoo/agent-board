/** What the grouping needs of a card: its number and its epic. */
export interface Groupable {
  id: number;
  epic: { id: string; color: string } | null;
}

export interface EpicGroup<T> {
  /** The epic ID, or `null` for the cards without an epic. */
  key: string | null;
  /** The epic color for the thin edge of the cell; `null` for the cards without an epic. */
  color: string | null;
  items: T[];
}

/** Groups the cards by epic in the order the epics first appear; the cards without an epic come last. */
export function groupByEpic<T>(items: readonly T[], read: (item: T) => Groupable): EpicGroup<T>[] {
  const groups: EpicGroup<T>[] = [];
  for (const item of items) {
    const { epic } = read(item);
    const key = epic?.id ?? null;
    const group = groups.find((g) => g.key === key);
    if (group) group.items.push(item);
    else groups.push({ key, color: epic?.color ?? null, items: [item] });
  }
  return [...groups.filter((g) => g.key !== null), ...groups.filter((g) => g.key === null)];
}

export type GroupState = 'none' | 'some' | 'all';

export function groupState<T>(
  group: EpicGroup<T>,
  read: (item: T) => Groupable,
  picked: ReadonlySet<number>,
): GroupState {
  const n = group.items.filter((item) => picked.has(read(item).id)).length;
  return n === 0 ? 'none' : n === group.items.length ? 'all' : 'some';
}

/** Picks the whole group, or clears it when it was already whole. */
export function toggleGroup<T>(
  group: EpicGroup<T>,
  read: (item: T) => Groupable,
  picked: ReadonlySet<number>,
): number[] {
  const all = groupState(group, read, picked) === 'all';
  const next = new Set(picked);
  for (const item of group.items) {
    if (all) next.delete(read(item).id);
    else next.add(read(item).id);
  }
  return [...next];
}

/**
 * The cards that really move when a person sends `picked` to Todo: the picked ones plus the other
 * Backlog cards of every epic that has a picked card. A card without an epic pulls nobody along,
 * and a card a person is still editing does not come along. The server applies the same rule.
 */
export function movingIds(
  backlog: readonly (Groupable & { draft: unknown })[],
  picked: readonly number[],
): number[] {
  const epics = new Set(
    backlog.filter((task) => picked.includes(task.id) && task.epic).map((task) => task.epic?.id),
  );
  return backlog
    .filter(
      (task) =>
        picked.includes(task.id) ||
        (task.draft === null && task.epic !== null && epics.has(task.epic.id)),
    )
    .map((task) => task.id);
}

/** The epics that have a picked card, in the order of the lane. */
export function pickedEpics(
  backlog: readonly Pick<Groupable, 'id' | 'epic'>[],
  picked: readonly number[],
): string[] {
  const epics: string[] = [];
  for (const task of backlog) {
    if (picked.includes(task.id) && task.epic && !epics.includes(task.epic.id)) {
      epics.push(task.epic.id);
    }
  }
  return epics;
}

/** How many cards of each epic moved, and how many had no epic, from the answer of a send. */
export interface MovedEpics {
  total: number;
  epics: { epicId: string; count: number }[];
}

/** The sentence of the toast after a send: what moved to Todo, by epic. `null` when no epic took part. */
export function movedMessage(
  t: (key: string, options?: Record<string, unknown>) => string,
  moved: MovedEpics,
): string | null {
  const inEpics = moved.epics.reduce((sum, e) => sum + e.count, 0);
  if (moved.epics.length === 0) return null;
  const parts = [...moved.epics.map((e) => ({ label: e.epicId, n: e.count }))];
  if (moved.total > inEpics)
    parts.push({ label: t('backlog.moved.noEpic'), n: moved.total - inEpics });
  const [only] = parts;
  if (parts.length === 1 && only) {
    return t('backlog.moved.one', { epic: only.label, count: only.n });
  }
  // Two epics are both named; with more, the first is named and the rest are counted.
  const shown = parts.length <= 2 ? parts : parts.slice(0, 1);
  const more = parts.length - shown.length;
  return t('backlog.moved.many', {
    count: moved.total,
    parts: shown
      .map((p) => t('backlog.moved.part', { epic: p.label, count: p.n }))
      .join(t('backlog.moved.sep')),
    rest: more > 0 ? t('backlog.moved.more', { count: more }) : '',
  });
}
