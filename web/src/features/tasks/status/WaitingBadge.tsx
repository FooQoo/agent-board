import { HourglassIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';

/**
 * Marks a Todo card of an epic that cannot run yet: the card before it in the epic's order is not
 * done. It appears with the Summary's `waitingFor` and goes when that card is done.
 */
export function WaitingBadge({ after }: { after: number }) {
  const { t } = useTranslation();
  return (
    <span className="card__waiting" data-waiting-for={after}>
      <HourglassIcon aria-hidden="true" focusable="false" />
      {/* One run of text beside the icon: a narrow card wraps it under itself, never leaving the icon alone. */}
      <span className="card__waiting-text">
        <span className="card__waiting-label">{t('order.waiting')}</span>{' '}
        <span className="card__waiting-after">{t('order.after', { id: after })}</span>
      </span>
    </span>
  );
}
