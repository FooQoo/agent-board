import { CheckIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { EpicTaskCounts } from '../../../shared/api/contracts';
import { isEpicComplete } from './epicComplete';

/** The mark an epic carries once every card is Done or archived; nothing while it is still open. */
export function EpicCompleteMark({ counts }: { counts: EpicTaskCounts | undefined }) {
  const { t } = useTranslation();
  if (!isEpicComplete(counts)) return null;
  return (
    <span className="epic-complete">
      <CheckIcon aria-hidden="true" focusable="false" />
      {t('epics.complete')}
    </span>
  );
}
