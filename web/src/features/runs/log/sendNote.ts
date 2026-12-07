import type { ProjectId } from '../../../shared/model/types';
import { reasonOf } from '../../../shared/api/errors';
import { postMessageRequest } from '../../../shared/model/messageRequest';
import type { EditorAttachment } from '../../../shared/ui/editor/attachmentTypes';
import { storedImageName } from '../../../shared/ui/editor/storedImageName';

/** The longest note the server keeps, in characters. */
export const NOTE_LIMIT = 20_000;

/** What the server did with a sent note. */
export type SendOutcome =
  | {
      ok: true;
      /** The id of the stored note. */
      noteId: string | null;
      /** The run that took the note in its live session. */
      liveWorkId: number | null;
      /** The run started by resuming the saved session to take the note. */
      resumedWorkId: number | null;
      /** Why the note was stored but not handed to the agent now, when it was not. */
      deliveryRefused: string | null;
    }
  | { ok: false; error: string };

/**
 * Sends a note to a card: `POST …/messages/requests` with the card as its target. For a card whose
 * run is live the server types it into the session; for a stopped card with a saved session it
 * resumes the session. Pictures go as `images` parts, named the way the server stores them. The error is the server's reason, or an empty string when it gave none.
 */
export async function sendNote(
  projectId: ProjectId,
  taskId: number,
  text: string,
  images: readonly EditorAttachment[] = [],
): Promise<SendOutcome> {
  const form = new FormData();
  form.append('text', text);
  form.append('targetTaskId', String(taskId));
  const taken = new Set<string>();
  for (const image of images) {
    if (!image.file) continue;
    const name = storedImageName(image, taken);
    taken.add(name.toLowerCase());
    form.append('images', image.file, name);
  }
  try {
    const body = await postMessageRequest<
      | {
          request?: { id?: string };
          liveWorkId?: number;
          resumedWorkId?: number;
          deliveryRefused?: string;
        }
      | undefined
    >(projectId, form);
    return {
      ok: true,
      noteId: body?.request?.id ?? null,
      liveWorkId: body?.liveWorkId ?? null,
      resumedWorkId: body?.resumedWorkId ?? null,
      deliveryRefused: body?.deliveryRefused ?? null,
    };
  } catch (cause) {
    return { ok: false, error: reasonOf(cause) };
  }
}
