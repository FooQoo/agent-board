import type { Task } from '../model/types';
import type { EditorAttachment } from '../ui/editor/attachmentTypes';
import { HttpError } from './errors';
import { sendForm, writeJson } from './http';

/** A card write's answer, which must hold the card. */
function withTask(body: { task?: Task } | undefined): { task: Task } {
  if (body?.task === undefined) throw new HttpError('Request failed (200)', 200, null, { body });
  return { task: body.task };
}

/** Posts with no body; the answer is `{task}`. */
export async function postEmpty(path: string): Promise<{ task: Task }> {
  return withTask(await writeJson<{ task?: Task }>('POST', path));
}

export async function postTask<T>(path: string, value: unknown): Promise<T> {
  return writeJson<T>('POST', path, value);
}

export function multipartBody(
  meta: Record<string, unknown>,
  attachments: readonly EditorAttachment[],
  removed: readonly string[] = [],
) {
  const form = new FormData();
  const additions = attachments.filter((a) => a.source === 'local');
  form.append(
    'metadata',
    JSON.stringify({
      ...meta,
      removeAttachmentIds: removed,
      attachments: additions.map((a) => ({ id: a.id, name: a.name })),
    }),
  );
  for (const attachment of attachments)
    if (attachment.source === 'local' && attachment.file)
      form.append('file', attachment.file, attachment.name);
  return form;
}

/** Sends a multipart card write; the answer is `{task}`. */
export async function sendMultipart(path: string, body: FormData, method: 'POST' | 'PATCH') {
  return withTask(await sendForm<{ task?: Task }>(method, path, body));
}

/** Sends a write that answers `{task}` (PATCH and PUT). */
export async function sendTask(
  method: 'PATCH' | 'PUT',
  path: string,
  value: unknown,
): Promise<{ task: Task }> {
  return withTask(await writeJson<{ task?: Task }>(method, path, value));
}
