import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { DecisionQuestion } from '../answer/DecisionQuestion';
import { RequestProgress } from './MessageDetailParts';
import { PlanOutcome } from './PlanOutcome';
import type { MessageDetail } from './model/messages';

/** An opened request: its text, how far it has come, and a way to withdraw it before it is picked up. */
export function RequestMessage({
  detail,
  back,
  projectId,
  resolveAttachment,
  resolveImage,
  failureText,
  withdrawable,
  busy,
  onWithdraw,
  onResend,
  onOpenLog,
}: {
  detail: MessageDetail;
  back: ReactNode;
  projectId: string;
  resolveAttachment?: (id: string) => string | null;
  resolveImage?: (src: string) => string | null;
  failureText: string | null;
  withdrawable: boolean;
  busy: boolean;
  onWithdraw: () => void;
  /** Sends the request again; absent when the screen cannot. */
  onResend?: () => void;
  /** Opens the log of the request's planning run; absent when the screen cannot. */
  onOpenLog?: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="message-detail">
      {back}
      {detail.planning ? (
        <PlanOutcome
          plan={detail.planning}
          projectId={projectId}
          busy={busy}
          reason={detail.planReason}
          onOpenLog={detail.hasPlanRun ? onOpenLog : undefined}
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
    </div>
  );
}
