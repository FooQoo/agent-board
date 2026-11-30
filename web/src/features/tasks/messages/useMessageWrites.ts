import type { ProjectId } from '@/shared/api/contracts';
import { useWrite } from '@/shared/data/react/use-write';
import type { EditorAttachment } from '@/shared/ui/editor/attachmentTypes';
import type { AnswerItem, ApprovalDecision, MessagesApi } from './model/messages';

/**
 * The writes of an open message: sending an answer, withdrawing a request, and deciding an approval request. Each is one
 * mutation that calls whatever `api` the screen was given. A second press while one is on its
 * way is refused (`answer` and `withdraw` resolve to `false`); a refusal rejects with the error
 * the api threw, for the screen to show.
 */
export function useMessageWrites(api: MessagesApi, projectId: ProjectId) {
  const answerWrite = useWrite<
    unknown,
    { answers: AnswerItem[]; attachments: readonly EditorAttachment[] }
  >({
    mutationKey: ['message-answer', projectId],
    mutationFn: ({ answers, attachments }) => api.answer(projectId, answers, attachments),
  });
  const withdrawWrite = useWrite<unknown, string>({
    mutationKey: ['message-withdraw', projectId],
    mutationFn: (messageId) => api.withdraw(projectId, messageId),
  });
  const resendWrite = useWrite<unknown, string>({
    mutationKey: ['message-resend', projectId],
    mutationFn: (text) => {
      if (!api.resend) return Promise.reject(new Error('This screen cannot send a request.'));
      return api.resend(projectId, text);
    },
  });
  const decideWrite = useWrite<unknown, { messageId: string; decision: ApprovalDecision }>({
    mutationKey: ['message-decide', projectId],
    mutationFn: ({ messageId, decision }) => {
      if (!api.decide) return Promise.reject(new Error('This screen cannot decide a request.'));
      return api.decide(projectId, messageId, decision);
    },
  });
  return {
    busy:
      answerWrite.isPending ||
      withdrawWrite.isPending ||
      decideWrite.isPending ||
      resendWrite.isPending,
    canResend: api.resend !== undefined,
    async decide(messageId: string, decision: ApprovalDecision) {
      if (decideWrite.isWriting()) return false;
      await decideWrite.mutateAsync({ messageId, decision });
      return true;
    },
    async answer(answers: AnswerItem[], attachments: readonly EditorAttachment[]) {
      if (answerWrite.isWriting()) return false;
      await answerWrite.mutateAsync({ answers, attachments });
      return true;
    },
    async resend(text: string) {
      if (resendWrite.isWriting()) return false;
      await resendWrite.mutateAsync(text);
      return true;
    },
    async withdraw(messageId: string) {
      if (withdrawWrite.isWriting()) return false;
      await withdrawWrite.mutateAsync(messageId);
      return true;
    },
  };
}
