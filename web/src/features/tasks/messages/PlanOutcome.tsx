import { useTranslation } from 'react-i18next';
import type { MessagePlan } from '@/shared/data/api/contracts';
import { Button } from '@/shared/ui/button';
import { historyLinkQuery } from '../results/resultLink';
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

/**
 * What became of a request that names no card: that its planning session is working, what the
 * plan made (the cards, or an epic and its cards), or why it failed, with a way to send the
 * request again.
 */
export function PlanOutcome({
  plan,
  projectId,
  busy,
  onResend,
}: {
  plan: MessagePlan;
  projectId: string;
  busy: boolean;
  /** Sends the request again; without it a failed plan offers no button. */
  onResend?: () => void;
}) {
  const { t } = useTranslation();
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
      {plan.cards.length > 0 && <CardLinks projectId={projectId} cards={plan.cards} />}
      {plan.state === 'done' && several && (
        <p className="plan-outcome__text">{t('messages.plan.why')}</p>
      )}
      {plan.state === 'failed' && (
        <>
          <p className="plan-outcome__text" role="alert">
            {t(`messages.plan.failure.${plan.failure ?? 'error'}`)}
          </p>
          {onResend && (
            <div className="message-bar">
              <Button type="button" variant="outline" disabled={busy} onClick={onResend}>
                {busy ? t('messages.plan.resending') : t('messages.plan.resend')}
              </Button>
            </div>
          )}
        </>
      )}
    </section>
  );
}
