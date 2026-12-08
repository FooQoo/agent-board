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

/**
 * A note this browser sent, from the moment it is sent until the card's list has it. It is one note
 * however its news arrives: the log's note event, the server's answer, or the card's list, in any
 * order, all land on this one bubble.
 */
export interface LocalNote {
  localId: string;
  text: string;
  /** When this browser sent it, in ms; a log note sent well before it is not this note. */
  sentAt: number;
  /** `null` while it is on its way; else the reason it was refused (empty when none was given). */
  failure: string | null;
  /** The pictures sent with it, shown from this browser until the server lists them. */
  images: NoteImage[];
  /**
   * The id of the stored note: the one the server took, or, with a `failure`, the one it stored
   * but could not hand to the agent. While a refused note is sent again it holds the old id, which
   * is being taken back.
   */
  noteId: string | null;
  /** The stage the server's answer named once it took the note; `null` before then. */
  confirmed: NoteStage | null;
}

/** The stage of a local note, by what is known of it so far. */
export function localStage(local: LocalNote): NoteStage {
  if (local.failure !== null) return local.noteId ? 'queued' : 'failed';
  return local.confirmed ?? 'sending';
}

/** How far back a log note may be from the time this browser sent a note and still be that note. */
const CLOCK_SLACK_MS = 30_000;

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
 *
 * A note this browser sent is one bubble whichever news of it comes first. Once the server named its
 * id, the note event or the listed note with that id is its bubble. Before that, a note event or a
 * listed note with an id no local note holds, the same text, and a time not well before the send is
 * taken as the earliest such note still being sent; the server's answer then pins it by id, so two
 * notes with the same text each keep their own bubble, stage, and pictures.
 */
export function joinNotes(
  items: readonly ChatItem[],
  notes: readonly TaskNote[],
  locals: readonly LocalNote[],
  nowMs: number = Date.now(),
): ChatRow[] {
  const byId = new Map(notes.map((note) => [note.id, note]));
  // The local notes the server took, by the id it gave them.
  const confirmed = new Map<string, LocalNote>();
  // A stored note that a local bubble stands for (its hand-over was refused, or it is being taken
  // back to send again) is not shown twice.
  const taken = new Set<string>();
  for (const local of locals) {
    if (!local.noteId) continue;
    if (local.confirmed !== null && local.failure === null) confirmed.set(local.noteId, local);
    else taken.add(local.noteId);
  }
  const sending = locals.filter((local) => local.failure === null && local.confirmed === null);
  // The local notes a row of the log or of the list already shows.
  const merged = new Set<string>();
  const localOf = (noteId: string | null, text: string, time: number | null) => {
    if (!noteId || taken.has(noteId)) return undefined;
    const held = confirmed.get(noteId);
    if (held) return held;
    if (locals.some((local) => local.noteId === noteId)) return undefined;
    return sending.find(
      (local) =>
        !merged.has(local.localId) &&
        local.text.trim() === text.trim() &&
        (time === null || time >= local.sentAt - CLOCK_SLACK_MS),
    );
  };
  const imagesOf = (note: TaskNote | undefined, local: LocalNote | undefined) =>
    note && note.images.length > 0 ? note.images : (local?.images ?? note?.images ?? []);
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
    const local = localOf(item.noteId, text, timeOf(item.event.ts));
    if (local) merged.add(local.localId);
    if (note) taken.add(note.id);
    rows.push({
      type: 'bubble',
      key: `e${item.key}`,
      text,
      stage: note ? stageOf(note) : (item.event.noteWay ?? 'live'),
      ts: item.event.ts,
      noteId: note?.id ?? item.noteId ?? undefined,
      images: imagesOf(note, local),
    });
  }
  for (const note of notes) {
    if (taken.has(note.id)) continue;
    const sent = timeOf(note.createdAt);
    const local = localOf(note.id, note.body, sent);
    const bubble: Bubble = {
      type: 'bubble',
      key: `n${note.id}`,
      text: note.body,
      stage: stageOf(note),
      ts: note.createdAt || undefined,
      noteId: note.id,
      images: imagesOf(note, local),
    };
    if (note.state === 'pending') {
      if (local) merged.add(local.localId);
      rows.push(bubble);
      continue;
    }
    const recent =
      firstTime === null
        ? nowMs - (sent ?? 0) < EARLIER_RUN_MS
        : (sent ?? 0) >= firstTime - EARLIER_RUN_MS;
    if (!recent || sent === null) continue;
    if (local) merged.add(local.localId);
    const at = rows.findIndex((row) => {
      const time = row.type === 'bubble' ? timeOf(row.ts) : itemTime(row);
      return time !== null && time > sent;
    });
    if (at === -1) rows.push(bubble);
    else rows.splice(at, 0, bubble);
  }
  for (const local of locals) {
    if (merged.has(local.localId)) continue;
    rows.push({
      type: 'bubble',
      key: `l${local.localId}`,
      text: local.text,
      stage: localStage(local),
      localId: local.localId,
      failure: local.failure ?? undefined,
      images: local.images,
    });
  }
  return rows;
}
