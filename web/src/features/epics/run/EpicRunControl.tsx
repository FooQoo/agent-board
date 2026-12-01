import { ScrollTextIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { type EpicRun, runNote } from '../../../shared/api/epicRun';
import './run.css';

/**
 * The state of an epic's run: the log of the run once it has one, and one line with the card that
 * is being done or the reason the run is not going on. The run starts from the "Run epic" button
 * of any of the epic's cards, so this control has no start button. The epic has no agent of its
 * own: the run takes the one its cards share, and a card's agent is changed on the card.
 */
export function EpicRunControl({
  run,
  onOpenLog,
}: {
  run: EpicRun;
  /** Opens the one log of the run, with a section for each card; absent until the epic has run. */
  onOpenLog?: () => void;
}) {
  const { t } = useTranslation();
  const note = runNote(run, t);
  return (
    <div className="epic-run" data-run-state={run.state}>
      {onOpenLog && (
        <Button type="button" size="s" variant="outline" onClick={onOpenLog}>
          <ScrollTextIcon aria-hidden="true" />
          {t('epic.runLog')}
        </Button>
      )}
      {note && (
        <span role="status" className="epic-run__note" data-stop-kind={run.stop?.kind ?? undefined}>
          {note}
        </span>
      )}
    </div>
  );
}
