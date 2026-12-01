import type { ApiError, ProjectId } from '../../../shared/api/contracts';
import { authHeaders, projectPath } from '../../../shared/api/http';
import { writeFailure } from '../../../shared/api/writeErrors';
import { i18n } from '../../../shared/i18n';
import type { EditorAttachment } from '../../../shared/ui/editor/attachmentTypes';
import { storedImageName } from '../../../shared/ui/editor/storedImageName';
import { headerName } from '../../../shared/brand';

export { storedImageName };

/** The longest request the server keeps, in characters. */
export const REQUEST_LIMIT = 20_000;

/** The multipart body of a request: the `text`, the card's number when it has one, and one `images` part per picture. */
export function buildRequestForm(
  text: string,
  attachments: readonly EditorAttachment[],
  targetTaskId?: number,
  options: {
    ifAwaiting?: 'withdraw';
    stop?: boolean;
    implement?: boolean;
    agentId?: string;
  } = {},
): FormData {
  const form = new FormData();
  const taken = new Set<string>();
  form.append('text', text);
  // A request with no card starts its planning session, as the server's plan start does.
  if (targetTaskId === undefined) {
    form.append('plan', 'true');
    // Going on to implementation is only for a request with no card.
    if (options.implement) form.append('implement', 'true');
    // The agent that plans it, only when the person chose one other than the default.
    if (options.agentId) form.append('agentId', options.agentId);
  } else form.append('targetTaskId', String(targetTaskId));
  if (options.ifAwaiting) form.append('ifAwaiting', options.ifAwaiting);
  if (options.stop) form.append('stop', 'true');
  for (const attachment of attachments) {
    if (attachment.source !== 'local' || !attachment.file) continue;
    const name = storedImageName(attachment, taken);
    taken.add(name.toLowerCase());
    form.append('images', attachment.file, name);
  }
  return form;
}

/** Sends a request to the agents: `POST /api/projects/{id}/messages/requests`. */
export async function sendMessageRequest(
  projectId: ProjectId,
  input: {
    text: string;
    attachments: readonly EditorAttachment[];
    targetTaskId?: number;
    ifAwaiting?: 'withdraw';
    stop?: boolean;
    implement?: boolean;
    agentId?: string;
  },
): Promise<void> {
  const response = await fetch(`${projectPath(projectId)}/messages/requests`, {
    method: 'POST',
    headers: {
      ...authHeaders(),
      [headerName('language')]: i18n.resolvedLanguage === 'ja' ? 'ja' : 'en',
    },
    body: buildRequestForm(input.text, input.attachments, input.targetTaskId, {
      ifAwaiting: input.ifAwaiting,
      stop: input.stop,
      implement: input.implement,
      agentId: input.agentId,
    }),
  });
  if (response.ok) return;
  // The planning start answers 409 with the reason as a plain string; the other refusals send an object.
  let error: ApiError['error'] | string | undefined;
  try {
    error = ((await response.json()) as { error?: ApiError['error'] | string }).error;
  } catch {
    error = undefined;
  }
  if (typeof error === 'string' && error !== '')
    throw writeFailure(error, response.status, null, null);
  const detail = typeof error === 'object' ? error : undefined;
  throw writeFailure(
    detail?.reason ?? `Request failed (${response.status})`,
    response.status,
    detail?.code ?? null,
    detail?.message ?? null,
  );
}
