/** The provider-neutral events of a run's log, as `GET …/run/log` sends them. */
export type LogKind = 'assistant_text' | 'tool_call' | 'tool_result' | 'status' | 'user_note';
export type LogStatus = 'started' | 'ended' | 'error' | 'turn_started' | 'turn_ended';

export interface LogEvent {
  seq: number;
  ts?: string;
  kind: LogKind;
  text?: string;
  tool?: { id: string; name: string; input: string; inputTruncated: boolean };
  result?: {
    toolId: string;
    output: string;
    truncated: boolean;
    totalBytes: number;
    isError: boolean;
  };
  status?: LogStatus;
  detail?: string;
  /** On a `user_note`: the id the note has in the card's note list; absent in older logs. */
  noteId?: string;
}

export interface RunLogEnd {
  exitCode: number | null;
  endedAt: number | null;
}

export interface RunLogState {
  workId: number | null;
  events: LogEvent[];
  /** The number the next event will get; a reconnect asks for events after `nextSeq - 1`. */
  nextSeq: number;
  live: boolean;
  /** How many older events the snapshot left out. */
  omittedBefore: number;
  end: RunLogEnd | null;
  /** The first snapshot has arrived. */
  loaded: boolean;
}

export const EMPTY_LOG: RunLogState = {
  workId: null,
  events: [],
  nextSeq: 0,
  live: true,
  omittedBefore: 0,
  end: null,
  loaded: false,
};

export interface Snapshot {
  workId: number;
  events: LogEvent[];
  nextSeq: number;
  live: boolean;
  omittedBefore?: number;
}

/**
 * Takes a snapshot in. The first one replaces what is shown; one that answers a reconnect
 * (`resumed`) only adds the events after the last one already held.
 */
export function applySnapshot(
  state: RunLogState,
  snapshot: Snapshot,
  resumed: boolean,
): RunLogState {
  const events = resumed ? addNewer(state.events, snapshot.events) : snapshot.events;
  return {
    ...state,
    workId: snapshot.workId,
    events,
    nextSeq: Math.max(state.nextSeq, snapshot.nextSeq),
    live: snapshot.live,
    omittedBefore: resumed ? state.omittedBefore : (snapshot.omittedBefore ?? 0),
    loaded: true,
  };
}

function addNewer(held: LogEvent[], more: LogEvent[]): LogEvent[] {
  const last = held.length > 0 ? (held[held.length - 1]?.seq ?? -1) : -1;
  let top = last;
  const fresh = more.filter((event) => {
    if (event.seq <= top) return false;
    top = event.seq;
    return true;
  });
  return fresh.length === 0 ? held : [...held, ...fresh];
}

/** Adds one event; one already held (a repeat after a reconnect) changes nothing. */
export function applyEvent(state: RunLogState, event: LogEvent): RunLogState {
  const events = addNewer(state.events, [event]);
  if (events === state.events) return state;
  return { ...state, events, nextSeq: Math.max(state.nextSeq, event.seq + 1) };
}

/** Adds several events at once; those already held change nothing. */
export function applyEvents(state: RunLogState, events: readonly LogEvent[]): RunLogState {
  const held = addNewer(
    state.events,
    [...events].sort((a, b) => a.seq - b.seq),
  );
  if (held === state.events) return state;
  const last = held[held.length - 1]?.seq ?? -1;
  return { ...state, events: held, nextSeq: Math.max(state.nextSeq, last + 1) };
}

export function applyEnd(state: RunLogState, end: RunLogEnd): RunLogState {
  return { ...state, live: false, end };
}

/** How many lines of a tool's output show before it is collapsed. */
export const COLLAPSED_LINES = 6;

/** One line of the conversation: a tool call is shown together with its result. */
export type LogRow =
  | { type: 'text'; event: LogEvent }
  | { type: 'note'; event: LogEvent }
  | { type: 'status'; event: LogEvent }
  | { type: 'tool'; event: LogEvent; result: LogEvent | null }
  | { type: 'result'; event: LogEvent };

/** The rows built so far, with what is needed to add the next events without a rebuild. */
export interface RowsState {
  rows: LogRow[];
  /** The index in `rows` of each open tool call, by tool id. */
  calls: Map<string, number>;
  /** How many events the rows hold, and the first and the last of them. */
  count: number;
  first: LogEvent | null;
  last: LogEvent | null;
}

export const NO_ROWS: RowsState = { rows: [], calls: new Map(), count: 0, first: null, last: null };

/**
 * Adds `events` to the rows. Only a tool call that gets its result is given a new row object; every
 * other row keeps its identity, so a memoized row component does not draw again.
 */
function addEvents(rows: LogRow[], calls: Map<string, number>, events: readonly LogEvent[]): void {
  for (const event of events) {
    switch (event.kind) {
      case 'assistant_text':
        rows.push({ type: 'text', event });
        break;
      case 'user_note':
        rows.push({ type: 'note', event });
        break;
      case 'status':
        rows.push({ type: 'status', event });
        break;
      case 'tool_call':
        if (event.tool) calls.set(event.tool.id, rows.length);
        rows.push({ type: 'tool', event, result: null });
        break;
      case 'tool_result': {
        const index = event.result ? calls.get(event.result.toolId) : undefined;
        const call = index === undefined ? undefined : rows[index];
        if (index !== undefined && call?.type === 'tool' && call.result === null) {
          rows[index] = { type: 'tool', event: call.event, result: event };
        } else rows.push({ type: 'result', event });
        break;
      }
    }
  }
}

/**
 * The rows for `events`. When `events` only adds to the events `previous` was built from (the usual
 * case while a run streams), the new events are added to a copy of its rows; otherwise the rows are
 * built again.
 */
export function extendRows(previous: RowsState, events: readonly LogEvent[]): RowsState {
  const first = events[0] ?? null;
  const last = events[events.length - 1] ?? null;
  const extends_ =
    previous.count > 0 &&
    events.length >= previous.count &&
    events[0] === previous.first &&
    events[previous.count - 1] === previous.last;
  const rows = extends_ ? previous.rows.slice() : [];
  const calls = extends_ ? new Map(previous.calls) : new Map<string, number>();
  addEvents(rows, calls, extends_ ? events.slice(previous.count) : events);
  return { rows, calls, count: events.length, first, last };
}

/** Groups the events into rows, pairing each tool result with the call it answers. */
export function buildRows(events: readonly LogEvent[]): LogRow[] {
  return extendRows(NO_ROWS, events).rows;
}
