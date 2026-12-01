import { ArrowLeftIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { WriteError } from '@/shared/api/writeErrors';
import { Badge } from '@/shared/ui/badge';
import { Button } from '@/shared/ui/button';
import { Spinner } from '@/shared/ui/spinner/Spinner';
import {
  type BrainstormRef,
  brainstormLabel,
  type MessageDetail,
  type NoteDelivery,
} from './model/messages';
import type { RequestPlan } from './model/requestPlan';

/** How a failed write is told: a conflict (409) is the question changing under the person. */
export function failureKey(error: unknown): 'conflict' | 'gone' | 'failed' {
  if (error instanceof WriteError && error.status === 409) return 'conflict';
  if (error instanceof WriteError && error.status === 404) return 'gone';
  return 'failed';
}

/** The line that tells a failed write: a refused withdrawal and a refused decision have their own words. */
export function failureLine(
  t: (key: string) => string,
  failure: 'conflict' | 'gone' | 'failed' | 'withdraw' | 'decide' | null,
): string | null {
  if (failure === null) return null;
  const name =
    failure === 'withdraw' ? 'withdrawFailed' : failure === 'decide' ? 'failed' : failure;
  return t(`messages.detail.${name}`);
}

export function DetailState({
  state,
  onReload,
}: {
  state: 'loading' | 'failed';
  onReload: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="message-detail__state" role={state === 'failed' ? 'alert' : undefined}>
      {state === 'failed' ? (
        <>
          <p>{t('messages.detail.loadFailed')}</p>
          <Button type="button" variant="outline" size="s" onClick={onReload}>
            {t('messages.detail.reload')}
          </Button>
        </>
      ) : (
        <Spinner size="lg" label={t('messages.detail.loading')} />
      )}
    </div>
  );
}

export function BackButton({ onBack }: { onBack: () => void }) {
  const { t } = useTranslation();
  return (
    <Button
      type="button"
      variant="outline"
      size="s"
      className="message-detail__back"
      onClick={onBack}
    >
      <ArrowLeftIcon aria-hidden="true" />
      {t('messages.detail.back')}
    </Button>
  );
}

/** The tasks an open message holds back. */
export function BlocksNote({ tasks, notice }: { tasks: readonly number[]; notice?: boolean }) {
  const { t } = useTranslation();
  // A notice holds nothing back, so it does not say the cards stay blocked.
  if (notice || tasks.length === 0) return null;
  const ids = tasks.map((id) => `#${id}`).join(' ');
  return <p className="message-detail__blocks">{t('messages.detail.blocks', { tasks: ids })}</p>;
}

/** Which epic or task a brainstorm question is about, so each question names its target. */
export function BrainstormBadge({ target }: { target: BrainstormRef }) {
  const { t } = useTranslation();
  return (
    <p className="message-detail__brainstorm">
      <Badge variant="muted">
        {t('mode.brainstormBadge', { target: brainstormLabel(target) })}
      </Badge>
    </p>
  );
}

/** The reason an agent gave for asking during sleep mode, so the person sees why it came through. */
export function UrgentNote({ reason }: { reason: string }) {
  const { t } = useTranslation();
  return (
    <p className="message-detail__brainstorm">
      <Badge variant="destructive">{t('messages.detail.urgent')}</Badge> {reason}
    </p>
  );
}

/** A notice is shown apart from the decisions: the agent went on without waiting for an answer. */
export function NoticeNote() {
  const { t } = useTranslation();
  return (
    <p className="message-detail__brainstorm">
      <Badge variant="outline">{t('messages.type.notice')}</Badge> {t('messages.detail.noticeNote')}
    </p>
  );
}

/** The marks above an opened question: a notice, its brainstorm target, and why it is urgent. */
export function QuestionMarks({ detail }: { detail: MessageDetail }) {
  return (
    <>
      {detail.notice && <NoticeNote />}
      {detail.brainstorm && <BrainstormBadge target={detail.brainstorm} />}
      {detail.urgent && <UrgentNote reason={detail.urgent} />}
    </>
  );
}

/**
 * How far a request that asked to go on to implementation has come: the planning session, the one
 * card it made, and that card's run, or the reason the board started none. Nothing for a request
 * that only planned.
 */
export function PlanChain({ plan }: { plan: RequestPlan | null | undefined }) {
  const { t } = useTranslation();
  if (!plan) return null;
  const run = plan.implementation;
  return (
    <ul className="message-detail__chain" aria-label={t('messages.detail.plan.label')}>
      <li>{t(`messages.detail.plan.${plan.state}`)}</li>
      {plan.state === 'ended' && plan.cards.length === 1 && (
        <li>{t('messages.detail.plan.card', { id: plan.cards[0] })}</li>
      )}
      {run && (
        <li>
          {t(
            run.state === 'ended' && run.exitCode !== 0
              ? 'messages.detail.plan.runFailed'
              : `messages.detail.plan.run.${run.state}`,
            { id: run.taskId },
          )}
        </li>
      )}
      {plan.followUp && <li>{plan.followUp}</li>}
    </ul>
  );
}

/** How far a note for a card has come; nothing while it is only stored. */
export function DeliveryNote({ delivery }: { delivery: NoteDelivery | null | undefined }) {
  const { t } = useTranslation();
  if (delivery !== 'delivered' && delivery !== 'acknowledged') return null;
  return <p className="message-detail__blocks">{t(`messages.detail.delivery.${delivery}`)}</p>;
}

/** What a request for a card, or a request that goes on to implementation, shows of its progress. */
export function RequestProgress({
  delivery,
  plan,
}: {
  delivery: NoteDelivery | null | undefined;
  plan: RequestPlan | null | undefined;
}) {
  return (
    <>
      <DeliveryNote delivery={delivery} />
      <PlanChain plan={plan} />
    </>
  );
}
