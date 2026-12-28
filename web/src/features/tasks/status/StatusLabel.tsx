import { useTranslation } from 'react-i18next';
import { CheckIcon, ClockIcon, LoaderIcon } from 'lucide-react';
import { Badge } from '@/shared/ui/badge';
import type { CardStatus } from '../../../shared/model/cardStatus';
import { runReasonText } from './runReason';

type Variant = 'default' | 'secondary' | 'outline' | 'muted' | 'pending';

/** The badge's color and icon for each state; the icons are decoration next to the text. */
function lookOf(status: CardStatus): { variant: Variant; icon: React.ReactNode } {
  switch (status.value) {
    case 'doing':
      return { variant: 'default', icon: null };
    case 'done':
      return {
        variant: 'secondary',
        icon: <CheckIcon aria-hidden="true" className="text-[var(--r-done)]" />,
      };
    case 'backlog':
    case 'todo':
      return { variant: 'outline', icon: null };
    case 'running':
      return {
        variant: 'secondary',
        icon: <LoaderIcon aria-hidden="true" className="spinner text-[var(--r-text2)]" />,
      };
    case 'paused':
      return { variant: 'outline', icon: <ClockIcon aria-hidden="true" /> };
    default:
      return { variant: 'muted', icon: null };
  }
}

/**
 * A card's state as one badge: its lane or its run state, as
 * `cardStatusOf` decides. A run state is followed by its reason when the scheduler gave one.
 */
export function StatusLabel({ status }: { status: CardStatus }) {
  const { t } = useTranslation();
  const text = t(status.labelKey);
  const { variant, icon } = lookOf(status);
  const reason = status.reason ? runReasonText(t, status.reason) : null;
  const whole = reason ? `${text} · ${reason}` : text;
  const kind = status.shows === 'lane' ? 'card' : 'agent';
  return (
    <Badge
      variant={variant}
      className={`status-label status-label--${kind} min-w-0 max-w-full status-label--${status.value}`}
      data-reason={reason ? status.reason?.reason : undefined}
      title={reason ? whole : undefined}
    >
      {icon}
      {/* The text is cut with an ellipsis when the row gives the chip less room than it needs. */}
      <span className={reason ? 'min-w-0 max-w-[13rem] truncate' : 'min-w-0 truncate'}>
        {whole}
      </span>
    </Badge>
  );
}
