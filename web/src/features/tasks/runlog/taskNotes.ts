import type { ProjectId } from '../../../shared/api/contracts';
import { getJson, projectPath } from '../../../shared/api/http';

/** A picture sent with a note: its stored name and where it is served. */
export interface NoteImage {
  name: string;
  url: string;
}

export type NoteState = 'pending' | 'delivered' | 'acknowledged';
export type NoteWay = 'live' | 'resume' | 'hook' | 'brief';

/** One note of a card's inbox, as `GET …/tasks/{id}/notes` sends it. */
export interface TaskNote {
  id: string;
  body: string;
  state: NoteState;
  /** How it reached the agent; `null` until delivered, or when it was not recorded. */
  way: NoteWay | null;
  createdAt: string;
  deliveredAt: string | null;
  images: NoteImage[];
}

const STATES: readonly string[] = ['pending', 'delivered', 'acknowledged'];
const WAYS: readonly string[] = ['live', 'resume', 'hook', 'brief'];

function noteOf(raw: unknown, projectId: ProjectId): TaskNote | null {
  if (typeof raw !== 'object' || raw === null) return null;
  const value = raw as Record<string, unknown>;
  const delivery = (value.delivery ?? {}) as Record<string, unknown>;
  if (typeof value.id !== 'string' || typeof value.body !== 'string') return null;
  if (value.status === 'withdrawn') return null;
  const state = typeof delivery.state === 'string' && STATES.includes(delivery.state);
  const way = typeof delivery.way === 'string' && WAYS.includes(delivery.way);
  return {
    id: value.id,
    body: value.body,
    state: state ? (delivery.state as NoteState) : 'pending',
    way: way ? (delivery.way as NoteWay) : null,
    createdAt: typeof value.createdAt === 'string' ? value.createdAt : '',
    deliveredAt: typeof delivery.deliveredAt === 'string' ? delivery.deliveredAt : null,
    images: (Array.isArray(value.images) ? value.images : [])
      .filter((name): name is string => typeof name === 'string')
      .map((name) => ({
        name,
        url: `${projectPath(projectId)}/messages/${encodeURIComponent(value.id as string)}/attachments/${encodeURIComponent(name)}`,
      })),
  };
}

/** The card's notes, oldest first; a withdrawn note is left out. */
export async function fetchTaskNotes(projectId: ProjectId, taskId: number): Promise<TaskNote[]> {
  const body = await getJson<{ notes?: unknown[] }>(
    `${projectPath(projectId)}/tasks/${taskId}/notes`,
  );
  const list = Array.isArray(body.notes) ? body.notes : [];
  return list.flatMap((raw) => noteOf(raw, projectId) ?? []);
}
