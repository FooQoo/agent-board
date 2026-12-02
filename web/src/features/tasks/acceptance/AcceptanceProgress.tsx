import { CircleCheckIcon, ListChecksIcon, TriangleAlertIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Badge } from '@/shared/ui/badge';
import { progressOf } from './model/acceptance';
import type { TaskSummary } from '../../../shared/api/contracts';
import './acceptance.css';

/**
 * The number of conditions done on a card, shown on the card and on the monitor. Nothing is shown for
 * a card without conditions; a card whose frontmatter cannot be read says so.
 */
export function AcceptanceProgress({
  task,
}: {
  task: Pick<TaskSummary, 'acceptance' | 'acceptanceError'>;
}) {
  const { t } = useTranslation();
  if (task.acceptanceError) {
    return (
      <Badge variant="destructive" role="status" className="acceptance-chip acceptance-chip--error">
        <TriangleAlertIcon aria-hidden="true" focusable="false" />
        <span>{t('acceptance.unreadable')}</span>
      </Badge>
    );
  }
  const { done, total, complete } = progressOf(task.acceptance);
  if (total === 0) return null;
  const progress = t('acceptance.progress', { done, total });
  const label = `${t('acceptance.title')} ${progress}`;
  return (
    <Badge
      className="acceptance-chip"
      variant={complete ? 'accent' : 'outline'}
      data-complete={complete ? 'true' : undefined}
      title={label}
    >
      {complete ? (
        <CircleCheckIcon aria-hidden="true" focusable="false" />
      ) : (
        <ListChecksIcon aria-hidden="true" focusable="false" />
      )}
      <span>{t('acceptance.chip', { done, total })}</span>
    </Badge>
  );
}
