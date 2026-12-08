import type { ChatItem } from './conversationModel';
import type { NoteImage } from '@/shared/ui/note-images/NoteImages';
import type { TaskNote } from './taskNotes';

/** Where a note is on its way to the agent; each stage has its own words, never a colour alone. */
export type NoteStage =
  | 'sending'
  | 'failed'
  | 'queued'
  | 'live'
  | 'resume'
  | 'hook'
  | 'brief'
  | 'plan'
  | 'delivered'
  | 'seen';

/** A note this browser sent and the server has not confirmed yet, or could not take. */
export interface LocalNote {
  localId: string;
  text: string;
  /** `null` while it is on its way; else the reason it was refused (empty when none was given). */
  failure: string | null;
  /** The pictures sent with it, shown from this browser until the server lists them. */
  images: NoteImage[];
  /** The id of the note when the server stored it but could not hand it to the agent now. */
  noteId: string | null;
}

/** A note as a bubble of the conversation. */
export interface Bubble {
  type: 'bubble';
  /** Unique among the rows: `e<seq>`, `n<id>` or `l<localId>`. */
  key: string;
  text: string;
  stage: NoteStage;
  ts?: string;
  noteId?: string;
  localId?: string;
  failure?: string;
  images: NoteImage[];
}

export type ChatRow = Exclude<ChatItem, { type: 'note' }> | Bubble;

/** A delivered note this much older than the log's first event belongs to an earlier run. */
const EARLIER_RUN_MS = 120_000;

/** The stage of a note by its delivery. */
export function stageOf(note: TaskNote): NoteStage {
  if (note.state === 'acknowledged') return 'seen';
  if (note.state === 'pending') return 'queued';
  return note.way ?? 'delivered';
}

function timeOf(ts: string | undefined): number | null {
  if (!ts) return null;
  const ms = Date.parse(ts);
  return Number.isNaN(ms) ? null : ms;
}

/** The time of the first event an item holds. */
function itemTime(item: ChatItem): number | null {
  switch (item.type) {
    case 'message':
      return timeOf(item.ts);
    case 'tools': {
      const first = item.entries[0];
      return timeOf((first?.call ?? first?.result)?.ts);
    }
    case 'subagent':
      return timeOf(item.call.ts);
    default:
      return timeOf(item.event.ts);
  }
}

/**
 * Joins the notes of the card to the conversation. A note event of the log takes the delivery of the
 * note with its id; an older log has no ids, so it takes the first note, not yet taken, with the same
 * text, in order. A note the log does not show is a bubble of its own: one still waiting comes after
 * the last event, and one delivered another way (a resume hands it over in the first instruction)
 * sits among the events by the time it was sent. The notes this browser is still sending come last.
 */
export function joinNotes(
  items: readonly ChatItem[],
  notes: readonly TaskNote[],
  locals: readonly LocalNote[],
  nowMs: number = Date.now(),
): ChatRow[] {
  const byId = new Map(notes.map((note) => [note.id, note]));
  // A stored note that a local bubble stands for (its hand-over was refused) is not shown twice.
  const taken = new Set<string>(locals.flatMap((local) => local.noteId ?? []));
  const rows: ChatRow[] = [];
  let firstTime: number | null = null;
  for (const item of items) {
    firstTime ??= itemTime(item);
    if (item.type !== 'note') {
      rows.push(item);
      continue;
    }
    const text = item.event.text ?? '';
    let note = item.noteId ? byId.get(item.noteId) : undefined;
    if (!note && !item.noteId) {
      note = notes.find((n) => !taken.has(n.id) && n.body.trim() === text.trim());
    }
    if (note) taken.add(note.id);
    rows.push({
      type: 'bubble',
      key: `e${item.key}`,
      text,
      stage: note ? stageOf(note) : (item.event.noteWay ?? 'live'),
      ts: item.event.ts,
      noteId: note?.id ?? item.noteId ?? undefined,
      images: note?.images ?? [],
    });
  }
  for (const note of notes) {
    if (taken.has(note.id)) continue;
    const sent = timeOf(note.createdAt);
    const bubble: Bubble = {
      type: 'bubble',
      key: `n${note.id}`,
      text: note.body,
      stage: stageOf(note),
      ts: note.createdAt || undefined,
      noteId: note.id,
      images: note.images,
    };
    if (note.state === 'pending') {
      rows.push(bubble);
      continue;
    }
    const recent =
      firstTime === null
        ? nowMs - (sent ?? 0) < EARLIER_RUN_MS
        : (sent ?? 0) >= firstTime - EARLIER_RUN_MS;
    if (!recent || sent === null) continue;
    const at = rows.findIndex((row) => {
      const time = row.type === 'bubble' ? timeOf(row.ts) : itemTime(row);
      return time !== null && time > sent;
    });
    if (at === -1) rows.push(bubble);
    else rows.splice(at, 0, bubble);
  }
  for (const local of locals) {
    rows.push({
      type: 'bubble',
      key: `l${local.localId}`,
      text: local.text,
      stage: local.failure === null ? 'sending' : local.noteId ? 'queued' : 'failed',
      localId: local.localId,
      failure: local.failure ?? undefined,
      images: local.images,
    });
  }
  return rows;
}
