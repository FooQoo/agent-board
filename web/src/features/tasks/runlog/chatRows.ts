import { useMemo, useRef } from 'react';
import {
  type ConversationState,
  NO_ITEMS,
  extendConversation,
  isAgentWorking,
} from './conversationModel';
import { type ChatRow, type LocalNote, joinNotes } from './noteDelivery';
import type { LogEvent } from './runLogModel';
import type { TaskNote } from './taskNotes';

const NO_NOTES: readonly TaskNote[] = [];
const NO_LOCALS: readonly LocalNote[] = [];

/** The rows of the conversation, and whether the agent is at work. */
export interface Chat {
  rows: ChatRow[];
  working: boolean;
}

/**
 * The conversation of `events` with the card's notes joined in. The items are built on from the
 * previous ones when the events only grew, so a long run costs what the new events cost.
 */
export function useChat(
  events: readonly LogEvent[],
  live: boolean,
  notes: readonly TaskNote[] = NO_NOTES,
  locals: readonly LocalNote[] = NO_LOCALS,
): Chat {
  const built = useRef<ConversationState>(NO_ITEMS);
  const source = useRef<readonly LogEvent[] | null>(null);
  if (source.current !== events) {
    built.current = extendConversation(built.current, events);
    source.current = events;
  }
  const { items } = built.current;
  const rows = useMemo(() => joinNotes(items, notes, locals), [items, notes, locals]);
  return { rows, working: isAgentWorking(events, live) };
}

/** The words a row holds, for a guess of its height. */
function linesOf(text: string, width: number): number {
  let lines = 0;
  for (const line of text.split('\n')) lines += Math.max(1, Math.ceil(line.length / width));
  return lines;
}

/** A row's height before it is measured; a good guess keeps the scroll bar from jumping. */
export function estimateRow(row: ChatRow | undefined): number {
  switch (row?.type) {
    case 'message':
      return linesOf(row.text, 80) * 21 + 20;
    case 'bubble':
      // The bubble's padding, the gap to its time and delivery, and the space above and below the note.
      return linesOf(row.text, 56) * 21 + 76;
    case 'status':
      return 20;
    case 'run':
      return 36;
    case 'tools':
      return 34;
    case 'subagent':
      return 44;
    default:
      return 48;
  }
}
