import { type ComponentProps, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ProjectId } from '@/shared/api/contracts';
import { resolveMessageImage } from '@/shared/api/messageAttachment';
import type { Message } from '@/shared/data/api/contracts';
import { attachmentNoticeText } from '@/shared/ui/editor/AttachmentPanel';
import { useAttachmentState } from '@/shared/ui/editor/useAttachmentState';
import { Surface } from '@/shared/ui/surface/Surface';
import { AnsweredMessage } from './AnsweredMessage';
import { RequestMessage } from './RequestMessage';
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
import { approvalRoute } from './model/approval';
import {
  canSendAnswer,
  type MessageDetail,
  type MessageTab,
  type MessagesApi,
} from './model/messages';
import type { MessagesPanelTarget } from './useMessagesPanel';
import { useMessageDetail } from './useMessageDetail';
import { useMessageWrites } from './useMessageWrites';
import { useScrollToTop } from './useScrollToTop';
import { useListedMessages } from './useListedMessages';
import { useSummaries } from './useSummaries';
import './messages.css';

export interface MessagesSurfaceProps {
  projectId: ProjectId;
  messages: readonly Message[];
  kind: 'dialog' | 'sheet';
  target: MessagesPanelTarget;
  api: MessagesApi;
  onChanged: () => void;
  onClose: () => void;
  onLeaveForResult?: (scrollTop: number) => void;
  onRefresh?: () => void;
  refreshing?: boolean;
  previewPull?: ComponentProps<typeof MessageList>['previewPull'];
  resolveAttachment?: (message: Message, attachmentId: string) => string | null;
  exclusive?: boolean;
}

/** The list of open messages and the opened one, in a modal on PC or a bottom sheet on a phone. */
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
  exclusive = true,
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

  const { shown, settled, listed } = useListedMessages(api, projectId, messages, openId);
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
  const approving = answering && detail?.approval != null;
  const sendable =
    answering &&
    detail !== null &&
    (!approving || api.decide !== undefined) &&
    !busy &&
    canSendAnswer(choices, chosen, text);
  const picturesAllowed = import.meta.env.MODE !== 'demo';
  const addImages = (files: File[]) => {
    const pictures = files.filter((file) => file.type.startsWith('image/'));
    if (pictures.length > 0) images.addFiles(pictures);
  };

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
    if (approving) return decide(opened.id);
    const answer = {
      questionId: opened.id,
      ...(chosen !== null ? { choiceId: chosen } : {}),
      ...(text.trim() !== '' ? { text } : {}),
    };
    return settle(() => writes.answer([answer], images.attachments), failureKey);
  };
  // An approval request is answered like any question, but through the orchestrator routes: the
  // choice picks the route, and the note of `other` goes with the denial.
  const decide = (messageId: string) => {
    const route = chosen === null ? null : approvalRoute(chosen, text);
    if (route === null) return;
    return settle(
      () => writes.decide(messageId, route.decision, route.note),
      (error) => (failureKey(error) === 'failed' ? 'decide' : failureKey(error)),
    );
  };
  const resend = () => detail && settle(() => writes.resend(detail.body), failureKey);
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
        messages={shown}
        settled={settled}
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
          hint={approving ? t('messages.detail.approval.hint') : null}
          error={failureText}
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
            images:
              picturesAllowed && !approving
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
        kind={kind}
        projectId={projectId}
        resolveAttachment={resolveAttachment}
        resolveImage={resolveImage}
        failureText={failureText}
        withdrawable={opened.turn === 'ai' && !opened.plan}
        busy={busy}
        onWithdraw={() => void withdraw()}
        onResend={writes.canResend ? () => void resend() : undefined}
        onOpenQuestion={(id) => {
          setFromList(true);
          show(id);
        }}
      />
    );
  }

  return (
    <Surface
      kind={kind}
      exclusive={exclusive}
      title={t('messages.title')}
      closeLabel={t('messages.list.close')}
      onClose={onClose}
      bodyRef={bodyRef}
      className={
        answering ? 'message-surface message-surface--answering decision-dialog' : 'message-surface'
      }
      footer={
        (answering || phoneBack) && (
          <MessageFooter
            back={phoneBack ? () => show(null) : null}
            sendable={answering}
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
  );
}

export type { MessageDetail };
