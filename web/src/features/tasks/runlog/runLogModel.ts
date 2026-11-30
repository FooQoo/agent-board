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
  const fresh = more.filter((event) => event.seq > last);
  return fresh.length === 0 ? held : [...held, ...fresh];
}

/** Adds one event; one already held (a repeat after a reconnect) changes nothing. */
export function applyEvent(state: RunLogState, event: LogEvent): RunLogState {
  const events = addNewer(state.events, [event]);
  if (events === state.events) return state;
  return { ...state, events, nextSeq: Math.max(state.nextSeq, event.seq + 1) };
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

/** Groups the events into rows, pairing each tool result with the call it answers. */
export function buildRows(events: readonly LogEvent[]): LogRow[] {
  const rows: LogRow[] = [];
  const calls = new Map<string, Extract<LogRow, { type: 'tool' }>>();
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
      case 'tool_call': {
        const row = { type: 'tool' as const, event, result: null };
        rows.push(row);
        if (event.tool) calls.set(event.tool.id, row);
        break;
      }
      case 'tool_result': {
        const call = event.result ? calls.get(event.result.toolId) : undefined;
        if (call && call.result === null) call.result = event;
        else rows.push({ type: 'result', event });
        break;
      }
    }
  }
  return rows;
}
