import { Trash2Icon } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useOpenRunLog } from '@/shared/lib/run-log/openRunLog';
import { Button } from '@/shared/ui/button';
import { NoteImages, type NoteImage } from '@/shared/ui/note-images/NoteImages';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';
import { DecisionQuestion } from '../answer/DecisionQuestion';
import { RequestProgress } from './MessageDetailParts';
import { PlanOutcome } from './PlanOutcome';
import type { MessageDetail } from './model/messages';

/**
 * The images sent with a request that its text does not already show: the request screen sends
 * them apart from the text, so they are listed under it. One the text embeds as
 * `attachments/<name>` is drawn in place and left out here.
 */
function sentImages(
  detail: MessageDetail,
  resolveImage: ((src: string) => string | null) | undefined,
): NoteImage[] {
  if (!resolveImage) return [];
  return (detail.images ?? []).flatMap((name) => {
    if (detail.body.includes(`attachments/${name}`)) return [];
    const url = resolveImage(`attachments/${name}`);
    return url ? [{ name, url }] : [];
  });
}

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
  onOpenQuestion,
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
  /** Opens a question the planning session left, in the same surface; absent when the screen cannot. */
  onOpenQuestion?: (questionId: string) => void;
}) {
  const { t } = useTranslation();
  // The run log is hosted by the screen (RunLogHost): opening it closes the messages modal/sheet so
  // only the log stays on screen. Where there is no host, a log cannot be opened from here.
  const openRunLog = useOpenRunLog();
  const logTitle = detail.body.split('\n')[0]?.slice(0, 60) ?? detail.id;
  const openLog = () =>
    openRunLog?.({ kind: 'request', projectId, requestId: detail.id, title: logTitle });
  return (
    <div className="message-detail">
      {back}
      {detail.planning ? (
        <PlanOutcome
          plan={detail.planning}
          projectId={projectId}
          busy={busy}
          reason={detail.planning.reason}
          onOpenLog={detail.planning.hasRun && openRunLog ? openLog : undefined}
          onResend={onResend}
          onOpenQuestion={onOpenQuestion}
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
      <NoteImages
        images={sentImages(detail, resolveImage)}
        align="start"
        label={t('messages.detail.requestImages')}
      />
      {failureText !== null && (
        <p className="message-detail__error" role="alert">
          {failureText}
        </p>
      )}
      {withdrawable && (
        <div className="message-bar">
          <Button type="button" variant="outline" busy={busy} onClick={onWithdraw}>
            {busy ? <SpinnerIcon size="inherit" /> : <Trash2Icon aria-hidden="true" />}
            {t('messages.detail.withdraw')}
          </Button>
        </div>
      )}
    </div>
  );
}
