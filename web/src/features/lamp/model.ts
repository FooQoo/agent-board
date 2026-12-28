// What the Lamp board shows: the sessions the server sends, their order, and how the cards are
// dealt into rows that fill the screen. No React and no DOM.

export type LampState = 'working' | 'waiting' | 'done';
export type LampReason = 'thinking' | 'tool' | 'permission' | 'reply' | 'interrupted';

export interface LampSubagent {
  type: string;
  since: number;
}

/** One chat of a coding agent, as the server shows it. */
export interface LampSession {
  source: string;
  session: string;
  project: string;
  /** The board project the chat belongs to, when its folder is bound to one. */
  boardProject: string | null;
  title: string | null;
  state: LampState;
  reason: LampReason | null;
  detail: string | null;
  /** The kind of the subagent that waits, when it is not the chat itself. */
  agent: string | null;
  /** When the current state began, in Unix milliseconds (server clock). */
  since: number;
  /** When the current piece of work began. */
  startedAt: number;
  subagents: LampSubagent[];
}

export interface LampSnapshot {
  /** The server's clock when it sent the board. */
  now: number;
  sessions: LampSession[];
}

/** A stopped card keeps its bright fill this long, then dims. */
export const FRESH_MS = 5 * 60_000;

const STATES: readonly string[] = ['working', 'waiting', 'done'];
const REASONS: readonly string[] = ['thinking', 'tool', 'permission', 'reply', 'interrupted'];

const text = (value: unknown): string | null =>
  typeof value === 'string' && value !== '' ? value : null;
const time = (value: unknown): number =>
  typeof value === 'number' && Number.isFinite(value) ? value : 0;

function parseSession(value: unknown): LampSession | null {
  if (typeof value !== 'object' || value === null) return null;
  const v = value as Record<string, unknown>;
  const source = text(v.source);
  const session = text(v.session);
  const state = text(v.state);
  if (!source || !session || !state || !STATES.includes(state)) return null;
  const reason = text(v.reason);
  const subagents = Array.isArray(v.subagents)
    ? v.subagents.flatMap((a: unknown) => {
        const type = text((a as { type?: unknown } | null)?.type);
        return type ? [{ type, since: time((a as { since?: unknown }).since) }] : [];
      })
    : [];
  return {
    source,
    session,
    project: text(v.project) ?? 'unknown',
    boardProject: text(v.boardProject),
    title: text(v.title),
    state: state as LampState,
    reason: reason && REASONS.includes(reason) ? (reason as LampReason) : null,
    detail: text(v.detail),
    agent: text(v.agent),
    since: time(v.since),
    startedAt: time(v.startedAt),
    subagents,
  };
}

/** Reads the board the server sent; what cannot be read is left out. */
export function parseSnapshot(value: unknown): LampSnapshot {
  const v = (typeof value === 'object' && value !== null ? value : {}) as Record<string, unknown>;
  const sessions = Array.isArray(v.sessions)
    ? v.sessions.map(parseSession).filter((s): s is LampSession => s !== null)
    : [];
  return { now: time(v.now), sessions };
}

export const sessionKey = (s: LampSession): string => `${s.source}:${s.session}`;

/** The big text of a card: the chat's name when known, otherwise its folder. */
export const nameOf = (s: LampSession): string => s.title ?? s.project;

export const isAged = (s: LampSession, now: number): boolean =>
  s.state !== 'working' && now - s.since > FRESH_MS;

/** The parts of a duration, for the words of a language. */
export type Duration =
  | { unit: 'seconds'; count: number }
  | { unit: 'minutes'; count: number }
  | { unit: 'hours'; hours: number; minutes: number };

export function duration(ms: number): Duration {
  const s = Math.max(0, Math.floor(ms / 1000));
  if (s < 60) return { unit: 'seconds', count: s };
  const m = Math.floor(s / 60);
  if (m < 60) return { unit: 'minutes', count: m };
  return { unit: 'hours', hours: Math.floor(m / 60), minutes: m % 60 };
}

/** The subagents by kind, in the order they started: `[['Explore', 2], ['Plan', 1]]`. */
export function subagentKinds(s: LampSession): [string, number][] {
  const counts = new Map<string, number>();
  for (const a of s.subagents) counts.set(a.type, (counts.get(a.type) ?? 0) + 1);
  return [...counts];
}

/** One row of the board: its share of the height and its cards. */
export interface LampLine {
  weight: number;
  cards: LampSession[];
}

/** The number of rows that lets the text of `count` cards be largest in the space. */
export function rowsFor(count: number, width: number, height: number): number {
  let best = 1;
  let bestSize = 0;
  for (let rows = 1; rows <= count; rows++) {
    const size = Math.min(height / rows, width / Math.ceil(count / rows) / 2.8);
    if (size > bestSize) [best, bestSize] = [rows, size];
  }
  return best;
}

/** Splits the cards into rows of nearly equal length; the longer ones come last. */
export function deal<T>(cards: T[], rows: number): T[][] {
  const out: T[][] = [];
  for (let row = 0; cards.length > 0 && row < rows; row++) {
    out.push(
      cards.slice(
        Math.floor((row * cards.length) / rows),
        Math.floor(((row + 1) * cards.length) / rows),
      ),
    );
  }
  return out;
}

/**
 * The rows of the board. Waiting chats come first (the longest wait first), then finished ones
 * (the most recent first); freshly stopped chats lead and the first of them gets the most room.
 * Working chats share the rest. In each part the chats of `project`, the board project on screen,
 * come before the other projects'. Rows share the height by weight, so the cards fill the screen.
 */
export function layout(
  sessions: LampSession[],
  now: number,
  width: number,
  height: number,
  project?: string | null,
): LampLine[] {
  const here = (s: LampSession) => Boolean(project) && s.boardProject === project;
  const hereFirst = (list: LampSession[]) => [
    ...list.filter(here),
    ...list.filter((s) => !here(s)),
  ];
  const waiting = sessions.filter((s) => s.state === 'waiting').sort((a, b) => a.since - b.since);
  const done = sessions.filter((s) => s.state === 'done').sort((a, b) => b.since - a.since);
  const working = hereFirst(
    sessions
      .filter((s) => s.state === 'working')
      .sort((a, b) => nameOf(a).localeCompare(nameOf(b))),
  );
  const ordered = [...waiting, ...done];
  const fresh = ordered.filter((s) => !isAged(s, now));
  const stopped = hereFirst([...fresh, ...ordered.filter((s) => isAged(s, now))]);
  const lead = stopped[0];
  const hero = lead && !isAged(lead, now) ? stopped.splice(0, 1) : [];
  const stoppedHeight = hero.length > 0 ? height / 3 : height * 0.7;
  const workingHeight = hero.length > 0 || stopped.length > 0 ? height / 6 : height;
  return [
    ...deal(hero, 1).map((cards) => ({ weight: 6, cards })),
    ...deal(stopped, rowsFor(stopped.length, width, stoppedHeight)).map((cards) => ({
      weight: 2.6,
      cards,
    })),
    ...deal(working, rowsFor(working.length, width, workingHeight)).map((cards) => ({
      weight: 1.4,
      cards,
    })),
  ];
}
