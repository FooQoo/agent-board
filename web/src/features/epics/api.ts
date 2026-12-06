import type { Draft, Epic, ProjectId } from '../../shared/api/contracts';
import { HttpError } from '../../shared/api/errors';
import { projectPath, request, sendForm, writeJson } from '../../shared/api/http';
import type { EditorAttachment } from '../../shared/ui/editor/attachmentTypes';

/** Sends a request whose answer is `{epic}`. */
async function sendEpic(
  method: 'POST' | 'PATCH',
  path: string,
  body: FormData | Record<string, unknown>,
): Promise<{ epic: Epic }> {
  const data =
    body instanceof FormData
      ? await sendForm<{ epic?: Epic }>(method, path, body)
      : await writeJson<{ epic?: Epic }>(method, path, body);
  if (data?.epic === undefined)
    throw new HttpError('Request failed (200)', 200, null, { body: data });
  return { epic: data.epic };
}

/**
 * Deletes an epic. The server answers 204 when it is gone and refuses with `epic_in_use` while a task
 * (archived ones included) still names it.
 */
export async function deleteEpic(projectId: ProjectId, epicId: string): Promise<void> {
  await request(`${projectPath(projectId)}/epics/${encodeURIComponent(epicId)}`, {
    method: 'DELETE',
  });
}

/** The name, color, draft flag or document of an epic. Only the given fields change. */
export function updateEpic(
  projectId: ProjectId,
  epicId: string,
  input: {
    name?: string;
    color?: string;
    draft?: Draft | null;
    document?: string;
    body?: string;
    /** The task order of the epic: one list of task IDs per wave, first wave first. */
    waves?: number[][];
  },
) {
  return sendEpic('PATCH', `${projectPath(projectId)}/epics/${encodeURIComponent(epicId)}`, input);
}

/** Adds images to an epic. The IDs of the images are the ones the screen made, so a retry is the same write. */
export function addEpicAttachments(
  projectId: ProjectId,
  epicId: string,
  attachments: readonly EditorAttachment[],
  requestId: string,
) {
  const form = new FormData();
  form.append(
    'metadata',
    JSON.stringify({
      requestId,
      attachments: attachments.map((a) => ({ id: a.id, name: a.name })),
    }),
  );
  for (const attachment of attachments)
    if (attachment.file) form.append('file', attachment.file, attachment.name);
  return sendEpic(
    'POST',
    `${projectPath(projectId)}/epics/${encodeURIComponent(epicId)}/attachments`,
    form,
  );
}

/** Removes one image from an epic. */
export function deleteEpicAttachment(projectId: ProjectId, epicId: string, attachmentId: string) {
  return writeJson<{ epic?: Epic }>(
    'DELETE',
    `${projectPath(projectId)}/epics/${encodeURIComponent(epicId)}/attachments/${encodeURIComponent(attachmentId)}`,
  ).then((data) => {
    if (data?.epic === undefined)
      throw new HttpError('Request failed (200)', 200, null, { body: data });
    return { epic: data.epic };
  });
}
