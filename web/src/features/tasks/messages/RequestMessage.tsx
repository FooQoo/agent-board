import { type ReactNode, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ProjectId } from '@/shared/api/contracts';
import { Button } from '@/shared/ui/button';
import { DecisionQuestion } from '../answer/DecisionQuestion';
import { RequestProgress } from './MessageDetailParts';
import { PlanOutcome } from './PlanOutcome';
import { RequestRunLog } from './RequestRunLog';
import { useOpenRunLog } from '../detail/RunLogHost';
import type { MessageDetail } from './model/messages';

/** An opened request: its text, how far it has come, and a way to withdraw it before it is picked up. */
export function RequestMessage({
  detail,
  back,
  kind = 'dialog',
  projectId,
  resolveAttachment,
  resolveImage,
  failureText,
  withdrawable,
  busy,
  onWithdraw,
  onResend,
}: {
  detail: MessageDetail;
  back: ReactNode;
  /** A modal on the PC, a bottom sheet on a phone: the log opens the same way. */
  kind?: 'dialog' | 'sheet';
  projectId: string;
  resolveAttachment?: (id: string) => string | null;
  resolveImage?: (src: string) => string | null;
  failureText: string | null;
  withdrawable: boolean;
  busy: boolean;
  onWithdraw: () => void;
  /** Sends the request again; absent when the screen cannot. */
  onResend?: () => void;
}) {
  const { t } = useTranslation();
  // When hosted inside the board's RunLogHost, opening the log closes the messages modal/sheet so
  // only the log stays on screen; standalone stories fall back to local state.
  const openRunLog = useOpenRunLog();
  const [logOpen, setLogOpen] = useState(false);
  const logTitle = detail.body.split('\n')[0]?.slice(0, 60) ?? detail.id;
  const openLog = () => {
    if (openRunLog) {
      openRunLog({ kind: 'request', projectId, requestId: detail.id, title: logTitle });
    } else {
      setLogOpen(true);
    }
  };
  return (
    <div className="message-detail">
      {back}
      {detail.planning ? (
        <PlanOutcome
          plan={detail.planning}
          projectId={projectId}
          busy={busy}
          reason={detail.planning.reason}
          onOpenLog={detail.planning.hasRun ? openLog : undefined}
          onResend={onResend}
        />
      ) : (
        <p className="message-detail__blocks">{t('messages.detail.requestNote')}</p>
      )}
      {detail.planningAgentLimit && (
        <p className="message-detail__blocks" role="status">
          {t('agentConnection.sessionLimitReached', detail.planningAgentLimit)}
        </p>
      )}
      <RequestProgress delivery={detail.delivery} plan={detail.plan} />
      <DecisionQuestion
        question={detail.body}
        resolveAttachment={resolveAttachment}
        resolveImage={resolveImage}
      />
      {failureText !== null && (
        <p className="message-detail__error" role="alert">
          {failureText}
        </p>
      )}
      {withdrawable && (
        <div className="message-bar">
          <Button type="button" variant="outline" disabled={busy} onClick={onWithdraw}>
            {busy ? t('messages.detail.withdrawing') : t('messages.detail.withdraw')}
          </Button>
        </div>
      )}
      {logOpen && (
        <RequestRunLog
          kind={kind}
          projectId={projectId as ProjectId}
          requestId={detail.id}
          title={detail.body.split('\n')[0]?.slice(0, 60) ?? detail.id}
          onClose={() => setLogOpen(false)}
        />
      )}
    </div>
  );
}
