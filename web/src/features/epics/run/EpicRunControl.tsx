import { ScrollTextIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { Agent } from '../../../shared/api/agents';
import { Button } from '@/shared/ui/button';
import { type EpicRun, runNote } from '../../../shared/api/epicRun';
import './run.css';

/**
 * The state of an epic's run: the epic's one agent, the log of the run once it has one, and one
 * line with the card that is being done or the reason the run is not going on. The run starts
 * from the "Run epic" button of any of the epic's cards, so this control has no start button.
 */
export function EpicRunControl({
  run,
  agents,
  busy,
  error,
  onAgent,
  onOpenLog,
}: {
  run: EpicRun;
  agents: readonly Agent[];
  busy: boolean;
  error: string | null;
  onAgent: (agentId: string | null) => void;
  /** Opens the one log of the run, with a section for each card; absent until the epic has run. */
  onOpenLog?: () => void;
}) {
  const { t } = useTranslation();
  const running = run.state === 'running';
  const note = error !== null ? error || t('epic.runFailed') : runNote(run, t);
  return (
    <div className="epic-run" data-run-state={run.state}>
      <label className="epic-run__agent">
        <span>{t('epic.runAgent')}</span>
        <select
          value={run.agentId ?? ''}
          disabled={busy || running}
          onChange={(event) => onAgent(event.target.value === '' ? null : event.target.value)}
        >
          <option value="">{t('epic.runNoAgent')}</option>
          {agents.map((agent) => (
            <option key={agent.id} value={agent.id}>
              {agent.name}
            </option>
          ))}
        </select>
      </label>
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
