import { useTranslation } from 'react-i18next';
import { Badge } from '@/shared/ui/badge';
import type { EpicTaskCounts as Counts } from '../../../shared/model/types';
import { LANES } from '../../../shared/model/lanes';

const GROUPS = [...LANES, 'archived'] as const;

/**
 * The four counts of an epic, in lane order, each with its name. A count is never shown as zero when
 * it could not be read: the list shows a dash instead.
 */
export function EpicTaskCounts({ counts }: { counts: Counts | undefined }) {
  const { t } = useTranslation();
  if (counts === undefined) return <span className="epic-counts epic-counts--missing">—</span>;
  return (
    <span className="epic-counts" role="group" aria-label={t('epics.countsLabel')}>
      {GROUPS.map((group) => (
        // One chip recipe for every count; Doing is emphasised by its colour only.
        <Badge
          key={group}
          variant="outline"
          className={`epic-counts__item epic-counts__item--${group}`}
        >
          <span className="epic-counts__name">{t(`epics.counts.${group}`)}</span>
          <span className="epic-counts__value">{counts[group] ?? 0}</span>
        </Badge>
      ))}
    </span>
  );
}
