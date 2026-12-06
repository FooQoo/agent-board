import type { ProjectId } from '@/shared/api/contracts';
import type { Message } from '@/shared/data/api/contracts';
import { getJson, projectPath, sendForm } from '@/shared/api/http';
import { postMessageRequest } from '@/shared/api/messageRequest';
import { answerOrchestratorRequest } from '@/shared/api/orchestrators';
import { postTask } from '@/shared/api/write';
import type { EditorAttachment } from '@/shared/ui/editor/attachmentTypes';
import { storedImageName } from '@/shared/ui/editor/storedImageName';
import {
  type AnswerItem,
  type MessageDetail,
  type MessagesApi,
  parseMessageDetail,
  parseSummaries,
} from './model/messages';
import { parseSettled, type SettledPage } from './model/settled';

const messagePath = (projectId: ProjectId, messageId: string) =>
  `${projectPath(projectId)}/messages/${encodeURIComponent(messageId)}`;

/** One message of the project with its full text, options and state. */
export async function fetchMessage(
  projectId: ProjectId,
  messageId: string,
): Promise<MessageDetail> {
  return parseMessageDetail(await getJson<unknown>(messagePath(projectId, messageId)));
}

/** Sends a person's answers to questions of the project; the server writes all of them or none. */
export async function answerMessages(
  projectId: ProjectId,
  answers: AnswerItem[],
  attachments: readonly EditorAttachment[] = [],
) {
  const local = attachments.filter((a) => a.source === 'local' && a.file);
  const [only] = answers;
  if (local.length === 0 || answers.length !== 1 || !only) {
    return postTask<{ questions: unknown[] }>(`${projectPath(projectId)}/messages/answers`, {
      answers,
    });
  }
  // Images go with the one question answered, as `images.<questionId>` parts.
  const form = new FormData();
  form.append('metadata', JSON.stringify({ answers }));
  const taken = new Set<string>();
  for (const attachment of local) {
    const name = storedImageName(attachment, taken);
    taken.add(name.toLowerCase());
    form.append(`images.${only.questionId}`, attachment.file as File, name);
  }
  return sendForm<{ questions: unknown[] }>(
    'POST',
    `${projectPath(projectId)}/messages/answers/multipart`,
    form,
  );
}

/** Takes back a request that no agent has picked up yet. */
export async function withdrawMessage(projectId: ProjectId, messageId: string) {
  return postTask<{ request: unknown }>(`${messagePath(projectId, messageId)}/withdraw`, {});
}

/** Sends the text of a request that failed to plan again, as a new request that names no card. */
export async function resendRequest(projectId: ProjectId, text: string) {
  const form = new FormData();
  form.append('text', text);
  form.append('plan', 'true');
  return postMessageRequest<unknown>(projectId, form);
}

/** The periodic summaries of the project that were not dismissed, newest first. */
export async function fetchSummaries(projectId: ProjectId) {
  return parseSummaries(await getJson<unknown>(`${projectPath(projectId)}/summaries`));
}

/** Sets a periodic summary aside. The record stays in the project's `notify/` files. */
export async function dismissSummary(projectId: ProjectId, summaryId: string) {
  return postTask<{ summary: unknown }>(
    `${projectPath(projectId)}/summaries/${encodeURIComponent(summaryId)}/dismiss`,
    {},
  );
}

/** One page of the finished questions or requests: `limit` messages of one kind after `cursor`. */
export async function fetchSettled(
  projectId: ProjectId,
  kind: Message['type'],
  limit: number,
  cursor: string | null,
): Promise<SettledPage> {
  const params = new URLSearchParams({ type: kind, limit: String(limit) });
  if (cursor !== null) params.set('cursor', cursor);
  return parseSettled(
    await getJson<unknown>(`${projectPath(projectId)}/messages/settled?${params}`),
  );
}

/** Sets a finished message aside from the lists. The record stays in the project's files. */
export async function setMessageAside(projectId: ProjectId, messageId: string) {
  return postTask<{ message: unknown }>(`${messagePath(projectId, messageId)}/set-aside`, {});
}

/** The routes of the PC board and of the phone screen served by the same app. */
export const messagesApi: MessagesApi = {
  read: fetchMessage,
  answer: answerMessages,
  withdraw: withdrawMessage,
  resend: resendRequest,
  decide: answerOrchestratorRequest,
  summaries: { list: fetchSummaries, dismiss: dismissSummary },
  settled: { list: fetchSettled, setAside: setMessageAside },
};
