import type { LogEvent } from './runLogModel';

/** A tool call with its result; either side is missing while it is waiting for the other. */
export interface ToolEntry {
  call: LogEvent | null;
  result: LogEvent | null;
}

/**
 * One thing in the conversation. Consecutive assistant text is one message, and consecutive tool
 * calls are one group, so the chat reads as turns and not as a stream of events. `key` is the seq of
 * the first event the item holds and does not change as the item grows.
 */
export type ChatItem =
  | { type: 'message'; key: number; text: string; ts?: string; lastSeq: number }
  | { type: 'tools'; key: number; entries: ToolEntry[]; hasError: boolean }
  | { type: 'note'; key: number; event: LogEvent; noteId: string | null }
  | { type: 'status'; key: number; event: LogEvent }
  /** Where a run of the card begins: the separator between two runs of the one conversation. */
  | { type: 'run'; key: number; event: LogEvent; running?: boolean }
  /**
   * A subagent the session started (for a card of an epic): its call, its result once it has one,
   * and the events of its work, which are folded under the call until the reader opens them.
   */
  | {
      type: 'subagent';
      key: number;
      call: LogEvent;
      result: LogEvent | null;
      nested: LogEvent[];
    };

type Calls = Map<string, { item: number; entry: number }>;
/** The item of each subagent call, by tool id. */
type Agents = Map<string, number>;

/** The items built so far, with what is needed to add the next events without a rebuild. */
export interface ConversationState {
  items: ChatItem[];
  /** Where each tool call sits, by tool id: its item and its entry in that item. */
  calls: Calls;
  /** Where each subagent call sits, by tool id. */
  agents: Agents;
  /** How many events the items hold, and the first and the last of them. */
  count: number;
  first: LogEvent | null;
  last: LogEvent | null;
}

export const NO_ITEMS: ConversationState = {
  items: [],
  calls: new Map(),
  agents: new Map(),
  count: 0,
  first: null,
  last: null,
};

/** Adds one result to a copy of the entries: to the entry of its call, else as an entry of its own. */
function withResult(entries: ToolEntry[], at: number | null, result: LogEvent): ToolEntry[] {
  if (at === null) return [...entries, { call: null, result }];
  return entries.map((entry, i) => (i === at ? { call: entry.call, result } : entry));
}

/**
 * Adds `events` to `items` and `calls`, which the caller owns. An item that grows is replaced by a
 * new object; every other item keeps its identity, so a memoized component does not draw again.
 * The turn markers are not items: they only tell whether the agent is working.
 */
function addEvents(
  items: ChatItem[],
  calls: Calls,
  agents: Agents,
  events: readonly LogEvent[],
): void {
  for (const event of events) {
    const tail = items[items.length - 1];
    // What a subagent says and does is folded under its call. A call that is not held (an older
    // part of the log that was left out) leaves its events in the conversation as they are.
    const home = event.parentToolId === undefined ? undefined : agents.get(event.parentToolId);
    const agent = home === undefined ? undefined : items[home];
    if (home !== undefined && agent?.type === 'subagent') {
      items[home] = { ...agent, nested: [...agent.nested, event] };
      continue;
    }
    if (event.kind === 'tool_call' && event.tool?.subagent) {
      agents.set(event.tool.id, items.length);
      items.push({ type: 'subagent', key: event.seq, call: event, result: null, nested: [] });
      continue;
    }
    const closes =
      event.kind === 'tool_result' ? agents.get(event.result?.toolId ?? '') : undefined;
    const closing = closes === undefined ? undefined : items[closes];
    if (closes !== undefined && closing?.type === 'subagent') {
      items[closes] = { ...closing, result: event };
      continue;
    }
    switch (event.kind) {
      case 'assistant_text': {
        const text = event.text ?? '';
        if (tail?.type === 'message') {
          items[items.length - 1] = {
            ...tail,
            text: tail.text === '' ? text : `${tail.text}\n\n${text}`,
            lastSeq: event.seq,
          };
        } else {
          items.push({ type: 'message', key: event.seq, text, ts: event.ts, lastSeq: event.seq });
        }
        break;
      }
      case 'user_note':
        items.push({ type: 'note', key: event.seq, event, noteId: event.noteId ?? null });
        break;
      case 'status':
        if (event.status === 'run_boundary') {
          items.push({ type: 'run', key: event.seq, event });
        } else if (event.status !== 'turn_started' && event.status !== 'turn_ended') {
          items.push({ type: 'status', key: event.seq, event });
        }
        break;
      case 'tool_call': {
        const entry: ToolEntry = { call: event, result: null };
        if (tail?.type === 'tools') {
          if (event.tool) {
            calls.set(event.tool.id, { item: items.length - 1, entry: tail.entries.length });
          }
          items[items.length - 1] = { ...tail, entries: [...tail.entries, entry] };
        } else {
          if (event.tool) calls.set(event.tool.id, { item: items.length, entry: 0 });
          items.push({ type: 'tools', key: event.seq, entries: [entry], hasError: false });
        }
        break;
      }
      case 'tool_result': {
        const result = event.result;
        const error = result?.isError === true;
        const place = result ? calls.get(result.toolId) : undefined;
        const home = place ? items[place.item] : undefined;
        if (place && home?.type === 'tools' && home.entries[place.entry]?.result === null) {
          items[place.item] = {
            ...home,
            entries: withResult(home.entries, place.entry, event),
            hasError: home.hasError || error,
          };
        } else if (tail?.type === 'tools') {
          items[items.length - 1] = {
            ...tail,
            entries: withResult(tail.entries, null, event),
            hasError: tail.hasError || error,
          };
        } else {
          items.push({
            type: 'tools',
            key: event.seq,
            entries: [{ call: null, result: event }],
            hasError: error,
          });
        }
        break;
      }
    }
  }
}

/**
 * The items for `events`. When `events` only adds to the events `previous` was built from (the usual
 * case while a run streams), the new events are added to a copy of its items; otherwise the items
 * are built again.
 */
export function extendConversation(
  previous: ConversationState,
  events: readonly LogEvent[],
): ConversationState {
  const first = events[0] ?? null;
  const last = events[events.length - 1] ?? null;
  const extends_ =
    previous.count > 0 &&
    events.length >= previous.count &&
    events[0] === previous.first &&
    events[previous.count - 1] === previous.last;
  const items = extends_ ? previous.items.slice() : [];
  const calls: Calls = extends_ ? new Map(previous.calls) : new Map();
  const agents: Agents = extends_ ? new Map(previous.agents) : new Map();
  addEvents(items, calls, agents, extends_ ? events.slice(previous.count) : events);
  return { items, calls, agents, count: events.length, first, last };
}

/** The items of `events`, built in one go. */
export function buildConversation(events: readonly LogEvent[]): ChatItem[] {
  return extendConversation(NO_ITEMS, events).items;
}

/**
 * Whether the agent is at work: the run is live and its last event is not the end of a turn. A
 * delivered note counts as work, because the agent takes it up before it writes anything.
 */
export function isAgentWorking(events: readonly LogEvent[], live: boolean): boolean {
  if (!live) return false;
  const last = events[events.length - 1];
  if (!last || last.kind !== 'status') return true;
  return last.status === 'turn_started' || last.status === 'started';
}
