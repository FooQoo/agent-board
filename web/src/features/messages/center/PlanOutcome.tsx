import { useTranslation } from 'react-i18next';
import type { MessagePlan } from '@/shared/data/api/contracts';
import { Button } from '@/shared/ui/button';
import { IconLabel } from '@/shared/ui/icon-label';
import { historyLinkQuery } from '../../../shared/lib/result-link/resultLink';
import { PlanBadge } from './PlanBadge';
import { isPlainPrimaryClick, openInPage } from './summaryResultLink';
import './plan-outcome.css';

/** The cards the plan made, each a real link that opens the card in the page. */
function CardLinks({ projectId, cards }: { projectId: string; cards: readonly number[] }) {
  const { t } = useTranslation();
  return (
    <ul className="plan-outcome__cards" aria-label={t('messages.plan.cardsLabel')}>
      {cards.map((id) => {
        const href = historyLinkQuery(projectId, id);
        return (
          <li key={id}>
            {href === null ? (
              <span>#{id}</span>
            ) : (
              <a
                href={href}
                aria-label={t('messages.plan.openCard', { id })}
                onClick={(event) => {
                  if (!isPlainPrimaryClick(event)) return;
                  event.preventDefault();
                  openInPage(href);
                }}
              >
                #{id}
              </a>
            )}
          </li>
        );
      })}
    </ul>
  );
}

/** The reasons a planning run stops for that the section says in words. */
const STOP_REASONS = new Set([
  'stopped_by_person',
  'retry_wait',
  'rate_limited',
  'auth_required',
  'failed',
  'ended_unmet',
  'denied',
  'stalled',
]);

/**
 * What became of a request that names no card: that its planning session is working, what the
 * plan made (the cards, or an epic and its cards), that it waits for the answer to a question it
 * left (with a way to open each open question), or why it failed, with a way to send the request
 * again.
 */
export function PlanOutcome({
  plan,
  projectId,
  busy,
  reason = null,
  onOpenLog,
  onResend,
  onOpenQuestion,
}: {
  plan: MessagePlan;
  projectId: string;
  busy: boolean;
  /** Why the planning run stopped, as the run state's reason code, when it did. */
  reason?: string | null;
  /** Opens the log of the planning run; without it the section offers no way to the log. */
  onOpenLog?: () => void;
  /** Sends the request again; without it a failed plan offers no button. */
  onResend?: () => void;
  /** Opens a question the planning session left; without it an awaiting plan offers no way to it. */
  onOpenQuestion?: (questionId: string) => void;
}) {
  const { t } = useTranslation();
  const openQuestions = (plan.questions ?? []).filter((question) => question.status === 'open');
  const several = plan.cards.length > 1 || plan.epicId !== null;
  return (
    <section className="plan-outcome" data-state={plan.state} aria-label={t('messages.plan.label')}>
      <p className="plan-outcome__status">
        <PlanBadge plan={plan} />
        <span>{t(`messages.plan.line.${plan.state}`)}</span>
      </p>
      {plan.state === 'done' && (
        <p className="plan-outcome__text">
          {plan.epicId
            ? t('messages.plan.epic', { epic: plan.epicId, count: plan.cards.length })
            : t('messages.plan.cards', { count: plan.cards.length })}
        </p>
      )}
      {plan.state === 'awaiting' && onOpenQuestion && openQuestions.length > 0 && (
        <div className="message-bar plan-outcome__questions">
          {openQuestions.map((question) => (
            <Button
              key={question.id}
              type="button"
              variant="outline"
              onClick={() => onOpenQuestion(question.id)}
            >
              {t('messages.plan.openQuestion', { id: question.id })}
            </Button>
          ))}
        </div>
      )}
      {plan.cards.length > 0 && <CardLinks projectId={projectId} cards={plan.cards} />}
      {plan.state === 'done' && several && (
        <p className="plan-outcome__text">{t('messages.plan.why')}</p>
      )}
      {onOpenLog && (
        <div className="message-bar">
          <Button type="button" variant="outline" onClick={onOpenLog}>
            {t('messages.plan.openLog')}
          </Button>
        </div>
      )}
      {plan.state !== 'done' && plan.state !== 'awaiting' && reason && STOP_REASONS.has(reason) && (
        <p className="plan-outcome__text" role="status">
          {t(`messages.plan.stoppedBecause.${reason}`)}
        </p>
      )}
      {plan.state === 'failed' && (
        <>
          <p className="plan-outcome__text" role="alert">
            {t(`messages.plan.failure.${plan.failure ?? 'error'}`)}
          </p>
          {onResend && (
            <div className="message-bar">
              <Button type="button" variant="outline" busy={busy} onClick={onResend}>
                <IconLabel busy={busy}>{t('messages.plan.resend')}</IconLabel>
              </Button>
            </div>
          )}
        </>
      )}
    </section>
  );
}
