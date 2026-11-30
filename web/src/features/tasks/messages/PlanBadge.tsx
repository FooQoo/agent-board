import { useTranslation } from 'react-i18next';
import type { MessagePlan } from '@/shared/data/api/contracts';
import { Badge } from '@/shared/ui/badge';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';

/**
 * The state of a request that names no card, from the planning session: working (with a turning
 * mark that stands still under reduced motion), made its cards, or failed.
 */
export function PlanBadge({ plan }: { plan: MessagePlan }) {
  const { t } = useTranslation();
  if (plan.state === 'planning')
    return (
      <Badge variant="pending">
        <SpinnerIcon size="sm" />
        {t('messages.plan.planning')}
      </Badge>
    );
  return (
    <Badge variant={plan.state === 'failed' ? 'destructive' : 'muted'}>
      {t(`messages.plan.${plan.state}`)}
    </Badge>
  );
}
