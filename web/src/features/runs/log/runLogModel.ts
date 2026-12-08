import type { Usage } from '../../../shared/usage/types';
import type { NoteWay } from './taskNotes';

/** The provider-neutral events of a run's log, as `GET …/run/log` sends them. */
export type LogKind = 'assistant_text' | 'tool_call' | 'tool_result' | 'status' | 'user_note';
export type LogStatus =
  | 'started'
  | 'ended'
  | 'error'
  | 'warning'
  | 'turn_started'
  | 'turn_ended'
  | 'run_boundary';

/** Where one run of the card begins in its whole log, and how that run went. */
export interface RunBoundary {
  workId: number;
  /** The position among the card's runs, from 1. */
  run: number;
  startedAt?: string;
  /** Absent while the run is going and when it never reported an end. */
  endedAt?: string;
  exitCode?: number;
  /** The run continued a provider session an earlier run saved. */
  resumed: boolean;
  /** The user stopped the run. */
  stopped: boolean;
  /** What the provider reported for the run; absent when nothing was recorded. */
  usage?: Usage;
}

export interface LogEvent {
  seq: number;
  ts?: string;
  kind: LogKind;
  text?: string;
  tool?: {
    id: string;
    name: string;
    input: string;
    inputTruncated: boolean;
    /** The call starts a subagent; its work is in the events that name this call. */
    subagent?: boolean;
    /** The card a subagent was started for (its description begins `Card #<id>`). */
    cardId?: number;
  };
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
  /** On a `user_note`: how the note reached the agent (typed in live, or handed to the run it started); absent in older logs. */
  noteWay?: NoteWay;
  /** On a `run_boundary` status: the run that begins here. */
  boundary?: RunBoundary;
  /** The subagent call this event belongs to, when a subagent did the work. */
  parentToolId?: string;
}

export interface RunLogEnd {
  exitCode: number | null;
  endedAt: number | null;
  /** The usage of the run that was live, when the provider reported one. */
  usage?: Usage;
}

export interface RunLogState {
  workId: number | null;
  events: LogEvent[];
  /** The number the next event will get; a reconnect asks for events after `nextSeq - 1`. */
  nextSeq: number;
  live: boolean;
  /** How many events of the oldest run read were left out to keep the snapshot short. */
  omittedBefore: number;
  /** How many older runs were not read at all; `before` loads them. */
  earlierRuns: number;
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
  earlierRuns: 0,
  end: null,
  loaded: false,
};

export interface Snapshot {
  /** The newest run; absent for a card that never ran. */
  workId?: number;
  events: LogEvent[];
  nextSeq: number;
  live: boolean;
  omittedBefore?: number;
  earlierRuns?: number;
}

/** What `before=<seq>` answers: the events of the runs before that number. */
export interface EarlierPage {
  events: LogEvent[];
  omittedBefore?: number;
  earlierRuns?: number;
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
    workId: snapshot.workId ?? null,
    events,
    // A first snapshot may be of another run than the one held, whose numbers start again.
    nextSeq: resumed ? Math.max(state.nextSeq, snapshot.nextSeq) : snapshot.nextSeq,
    live: snapshot.live,
    // A run that is live has not ended, whatever the log held before this snapshot.
    end: snapshot.live || !resumed ? null : state.end,
    omittedBefore: resumed ? state.omittedBefore : (snapshot.omittedBefore ?? 0),
    earlierRuns: resumed ? state.earlierRuns : (snapshot.earlierRuns ?? 0),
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

/**
 * Puts the events of earlier runs in front of the ones held. Events at or after the first one held
 * are dropped, so a page that overlaps what is shown changes nothing.
 */
export function applyEarlier(state: RunLogState, page: EarlierPage): RunLogState {
  const first = state.events[0]?.seq ?? Number.POSITIVE_INFINITY;
  const older = page.events.filter((event) => event.seq < first);
  return {
    ...state,
    events: older.length === 0 ? state.events : [...older, ...state.events],
    omittedBefore: page.omittedBefore ?? 0,
    earlierRuns: page.earlierRuns ?? 0,
  };
}
