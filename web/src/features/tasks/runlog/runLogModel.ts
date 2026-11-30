/** The provider-neutral events of a run's log, as `GET …/run/log` sends them. */
export type LogKind = 'assistant_text' | 'tool_call' | 'tool_result' | 'status' | 'user_note';
export type LogStatus = 'started' | 'ended' | 'error' | 'warning' | 'turn_started' | 'turn_ended';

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
    // A first snapshot may be of another run than the one held, whose numbers start again.
    nextSeq: resumed ? Math.max(state.nextSeq, snapshot.nextSeq) : snapshot.nextSeq,
    live: snapshot.live,
    end: resumed ? state.end : null,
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
