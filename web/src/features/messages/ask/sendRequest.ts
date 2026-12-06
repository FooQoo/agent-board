import type { ProjectId } from '../../../shared/api/contracts';
import { postMessageRequest } from '../../../shared/api/messageRequest';
import type { EditorAttachment } from '../../../shared/ui/editor/attachmentTypes';
import { storedImageName } from '../../../shared/ui/editor/storedImageName';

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
  await postMessageRequest<unknown>(
    projectId,
    buildRequestForm(input.text, input.attachments, input.targetTaskId, {
      ifAwaiting: input.ifAwaiting,
      stop: input.stop,
      implement: input.implement,
      agentId: input.agentId,
    }),
  );
}
