import { useTranslation } from 'react-i18next';
import { CheckIcon } from 'lucide-react';
import { Badge } from '@/shared/ui/badge';
import type { CardStatus } from '../../../shared/model/cardStatus';

type Variant = 'default' | 'secondary' | 'outline';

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
  }
}

/** A card's state as one badge: its lane, as `cardStatusOf` decides. */
export function StatusLabel({ status }: { status: CardStatus }) {
  const { t } = useTranslation();
  const text = t(status.labelKey);
  const { variant, icon } = lookOf(status);
  return (
    <Badge
      variant={variant}
      className={`status-label status-label--card min-w-0 max-w-full status-label--${status.value}`}
    >
      {icon}
      {/* The text is cut with an ellipsis when the row gives the chip less room than it needs. */}
      <span className="min-w-0 truncate">{text}</span>
    </Badge>
  );
}
