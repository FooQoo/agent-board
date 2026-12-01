import { type ComponentProps, useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ProjectId } from '@/shared/api/contracts';
import { resolveMessageImage } from '@/shared/api/messageAttachment';
import type { Message } from '@/shared/data/api/contracts';
import { attachmentNoticeText } from '@/shared/ui/editor/AttachmentPanel';
import { useAttachmentState } from '@/shared/ui/editor/useAttachmentState';
import { Surface } from '@/shared/ui/surface/Surface';
import { AnsweredMessage } from './AnsweredMessage';
import { RequestMessage } from './RequestMessage';
import { RequestRunLog } from './RequestRunLog';
import { AnswerColumn } from './AnswerColumn';
import { MessageFooter } from './MessageFooter';
import { DecisionQuestion } from '../answer/DecisionQuestion';
import { answerView } from './model/answerView';
import {
  BackButton,
  BlocksNote,
  DetailState,
  failureKey,
  failureLine,
  QuestionMarks,
} from './MessageDetailParts';
import { MessageList } from './MessageRows';
import {
  canSendAnswer,
  type ApprovalDecision,
  type MessageDetail,
  type MessageTab,
  type MessagesApi,
} from './model/messages';
import type { MessagesPanelTarget } from './useMessagesPanel';
import { useMessageDetail } from './useMessageDetail';
import { useMessageWrites } from './useMessageWrites';
import { useScrollToTop } from './useScrollToTop';
import { useSummaries } from './useSummaries';
import './messages.css';

export interface MessagesSurfaceProps {
  projectId: ProjectId;
  /** The open messages of the project. */
  messages: readonly Message[];
  /** A modal on the PC board, a bottom sheet on a phone. */
  kind: 'dialog' | 'sheet';
  /** Where the list opens. */
  target: MessagesPanelTarget;
  api: MessagesApi;
  /** An answer or a withdrawal was saved; the screen reads the project again at once. */
  onChanged: () => void;
  onClose: () => void;
  /**
   * A summary result was opened in the page. The list gives way to the task and comes back when
   * it closes (the host remembers the scroll position); without this the list just closes.
   */
  onLeaveForResult?: (scrollTop: number) => void;
  /** Pulling the list down from its top reads the messages again. */
  onRefresh?: () => void;
  /** The refresh the person asked for is running. */
  refreshing?: boolean;
  /** A story's still picture of the pull. */
  previewPull?: ComponentProps<typeof MessageList>['previewPull'];
  /** Turns an `attachment:<id>` image of a message into its URL; null when there is no such file. */
  resolveAttachment?: (message: Message, attachmentId: string) => string | null;
}

/**
 * The list of open messages and the opened one, in a modal or a bottom sheet. An opened question
 * is the question on the left and the answer on the right (stacked on a phone), with "Later" and
 * "Send answer" pinned in the footer. An opened request shows its text and can be withdrawn while
 * no agent has picked it up. Closed messages are never listed.
 */
export function MessagesSurface({
  projectId,
  messages,
  kind,
  target,
  api,
  onChanged,
  onClose,
  onLeaveForResult,
  onRefresh,
  refreshing,
  previewPull,
  resolveAttachment: resolveFor,
}: MessagesSurfaceProps) {
  const { t } = useTranslation();
  const [tab, setTab] = useState<MessageTab>(target.tab ?? 'fromAi');
  const [openId, setOpenId] = useState<string | null>(target.openId ?? null);
  // A message opened from a card or a review comes straight to its detail; only one opened from
  // the list offers the way back to it.
  const [fromList, setFromList] = useState(false);
  const [choiceId, setChoiceId] = useState<string | null>(null);
  const [text, setText] = useState('');
  const images = useAttachmentState({ resolveStoredUrl: () => '' });
  const writes = useMessageWrites(api, projectId);
  const busy = writes.busy;
  type Failure = 'conflict' | 'gone' | 'failed' | 'withdraw' | 'decide';
  const [failure, setFailure] = useState<Failure | null>(null);

  const listed = useMemo(
    () => messages.find((message) => message.id === openId) ?? null,
    [messages, openId],
  );
  // A message that leaves the list (answered, picked up, withdrawn) takes the person back to it.
  useEffect(() => {
    if (openId !== null && listed === null && !busy) setOpenId(null);
  }, [openId, listed, busy]);

  const summaries = useSummaries(api.summaries, projectId);
  const bodyRef = useScrollToTop<HTMLDivElement>(openId, target.scrollTop, !summaries.loading);

  const { detail, state, reload } = useMessageDetail(
    api.read,
    projectId,
    listed ? listed.id : null,
  );

  const show = (id: string | null) => {
    setOpenId(id);
    setChoiceId(null);
    setText('');
    images.clear();
    setFailure(null);
  };

  const opened = listed?.type === 'question' || listed?.type === 'request' ? listed : null;
  const choices = detail?.choices ?? [];
  const chosen = choiceId ?? (detail?.notice ? (detail.recommendedChoiceId ?? null) : null);
  const answering = opened?.type === 'question' && opened.turn === 'human';
  // A chat asking to manage the board is decided with one tap; no note or picture goes with it.
  const approving = answering && detail?.approval != null;
  const sendable =
    answering && !approving && detail !== null && !busy && canSendAnswer(choices, chosen, text);
  const picturesAllowed = import.meta.env.MODE !== 'demo'; // the demo build has nowhere to save them
  const addImages = (files: File[]) => {
    const pictures = files.filter((file) => file.type.startsWith('image/'));
    if (pictures.length > 0) images.addFiles(pictures);
  };

  // One write: it runs once, and a saved write closes the message and tells the host; a refusal
  // is named for the person.
  const settle = async (write: () => Promise<boolean>, failed: (error: unknown) => Failure) => {
    setFailure(null);
    try {
      if (!(await write())) return;
      onChanged();
      show(null);
    } catch (error) {
      setFailure(failed(error));
    }
  };
  const send = () => {
    if (!opened || !sendable) return;
    const answer = {
      questionId: opened.id,
      ...(chosen !== null ? { choiceId: chosen } : {}),
      ...(text.trim() !== '' ? { text } : {}),
    };
    return settle(() => writes.answer([answer], images.attachments), failureKey);
  };
  const decide = (decision: ApprovalDecision) =>
    opened &&
    settle(
      () => writes.decide(opened.id, decision),
      (error) => (failureKey(error) === 'failed' ? 'decide' : failureKey(error)),
    );
  const resend = () => detail && settle(() => writes.resend(detail.body), failureKey);
  // The log of the request's planning run opens over the request, which stays where it was.
  const [logOpen, setLogOpen] = useState(false);
  const withdraw = () =>
    opened &&
    settle(
      () => writes.withdraw(opened.id),
      () => 'withdraw',
    );

  const view = answerView({
    choiceId: chosen,
    text,
    busy,
    sendable: sendable === true,
    hasImages: images.attachments.length > 0,
  });
  const resolveAttachment =
    resolveFor && opened ? (id: string) => resolveFor(opened, id) : undefined;
  // The images sent with the message are written `attachments/<name>` in its body.
  const resolveImage = opened
    ? (src: string) => resolveMessageImage(projectId, opened.id, src)
    : undefined;
  const failureText = failureLine(t, failure);
  const phoneBack = kind === 'sheet' && fromList && opened !== null;
  const back = fromList && kind === 'dialog' ? <BackButton onBack={() => show(null)} /> : null;
  const blocks = opened && <BlocksNote tasks={opened.tasks} notice={opened.notice} />;

  let body: React.ReactNode;
  if (opened === null) {
    body = (
      <MessageList
        messages={messages}
        tab={tab}
        onTabChange={setTab}
        swipe
        kind={kind}
        onRefresh={kind === 'sheet' ? onRefresh : undefined}
        refreshing={refreshing}
        previewPull={previewPull}
        summaries={api.summaries ? summaries : undefined}
        onOpenResult={onLeaveForResult ?? onClose}
        onOpen={(message) => {
          setFromList(true);
          show(message.id);
        }}
      />
    );
  } else if (detail === null) {
    body = (
      <div className="message-detail message-detail--state">
        {back}
        <DetailState state={state === 'failed' ? 'failed' : 'loading'} onReload={reload} />
      </div>
    );
  } else if (opened.type === 'question' && !answering) {
    // Answered: the question and the answer, read only, until an AI takes the answer in.
    body = (
      <AnsweredMessage
        detail={detail}
        back={back}
        resolveAttachment={resolveAttachment}
        resolveImage={resolveImage}
      />
    );
  } else if (opened.type === 'question') {
    body = (
      <div className="decision-panel message-detail message-detail--panel">
        <div className="decision-panel__question message-detail__question">
          {back}
          <QuestionMarks detail={detail} />
          {blocks}
          <DecisionQuestion
            question={detail.body}
            resolveAttachment={resolveAttachment}
            resolveImage={resolveImage}
          />
        </div>
        <AnswerColumn
          approval={
            approving
              ? {
                  disabled: busy || !api.decide,
                  failed: failure === 'decide',
                  onDecide: (decision) => void decide(decision),
                }
              : null
          }
          error={failure === 'decide' ? null : failureText}
          fields={{
            choices,
            view,
            onChoiceChange: setChoiceId,
            onTextChange: setText,
            onClear: () => {
              setChoiceId(null);
              setText('');
              images.clear();
            },
            images: picturesAllowed
              ? {
                  attachments: images.attachments,
                  notice: images.error ? attachmentNoticeText(images.error, t) : '',
                  onFiles: addImages,
                  onRemove: images.remove,
                }
              : undefined,
          }}
        />
      </div>
    );
  } else {
    body = (
      <RequestMessage
        detail={detail}
        back={back}
        projectId={projectId}
        resolveAttachment={resolveAttachment}
        resolveImage={resolveImage}
        failureText={failureText}
        withdrawable={opened.turn === 'ai' && !opened.plan}
        busy={busy}
        onWithdraw={() => void withdraw()}
        onResend={writes.canResend ? () => void resend() : undefined}
        onOpenLog={() => setLogOpen(true)}
      />
    );
  }

  return (
    <>
      <Surface
        kind={kind}
        title={t('messages.title')}
        closeLabel={t('messages.list.close')}
        onClose={onClose}
        bodyRef={bodyRef}
        className={
          answering
            ? 'message-surface message-surface--answering decision-dialog'
            : 'message-surface'
        }
        footer={
          (answering || phoneBack) && (
            <MessageFooter
              back={phoneBack ? () => show(null) : null}
              sendable={answering && !approving}
              canSend={sendable === true}
              busy={busy}
              onLater={onClose}
              onSend={() => void send()}
            />
          )
        }
      >
        {body}
      </Surface>
      {logOpen && opened?.type === 'request' && detail !== null && (
        <RequestRunLog
          kind={kind}
          projectId={projectId}
          requestId={opened.id}
          title={detail.body.split('\n')[0]?.slice(0, 60) ?? opened.id}
          onClose={() => setLogOpen(false)}
        />
      )}
    </>
  );
}

export type { MessageDetail };
