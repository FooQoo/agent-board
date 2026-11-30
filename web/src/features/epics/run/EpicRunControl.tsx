import { PlayIcon, ScrollTextIcon, SquareIcon } from 'lucide-react';
import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';
import type { Agent } from '../../../shared/api/agents';
import { Button } from '@/shared/ui/button';
import type { EpicRun } from './runApi';
import './run.css';

/** The one line that says where the run stands, or why it is not going on. */
export function runNote(run: EpicRun, t: TFunction): string | null {
  if (run.state === 'running') {
    return run.currentTaskId === null
      ? t('epic.runWorking')
      : t('epic.runRunning', { id: run.currentTaskId });
  }
  const stop = run.stop;
  if (stop === null) {
    return run.mode === 'sequential'
      ? t('epic.runSequential', { reason: run.modeReason ?? '' })
      : null;
  }
  return t(`epic.runStopped.${stop.kind}`, {
    id: stop.taskId ?? '',
    defaultValue: stop.message,
  });
}

/** Whether the run cannot start: nothing is left, or the epic has no agent that can run it. */
export function cannotStart(run: EpicRun): boolean {
  return (
    run.state !== 'running' && (run.stop?.kind === 'nothing_left' || run.stop?.kind === 'no_agent')
  );
}

/**
 * The control of an epic's run: one "Run now" button that starts the epic's parent session (the
 * same button stops it while it goes, and continues it after a stop), the epic's one agent, and
 * one line with the card that is being done or the reason the run is not going on. It extends the
 * progress table instead of adding a screen.
 */
export function EpicRunControl({
  run,
  agents,
  busy,
  error,
  onStart,
  onStop,
  onAgent,
  onOpenLog,
}: {
  run: EpicRun;
  agents: readonly Agent[];
  busy: boolean;
  error: string | null;
  onStart: () => void;
  onStop: () => void;
  onAgent: (agentId: string | null) => void;
  /** Opens the one log of the run, with a section for each card; absent until the epic has run. */
  onOpenLog?: () => void;
}) {
  const { t } = useTranslation();
  const running = run.state === 'running';
  const note = error !== null ? error || t('epic.runFailed') : runNote(run, t);
  const label = running
    ? t('epic.runStop')
    : run.state === 'stopped'
      ? t('epic.runContinue')
      : t('epic.runStart');
  const Icon = running ? SquareIcon : PlayIcon;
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
      <Button
        type="button"
        size="s"
        variant={running ? 'outline' : 'default'}
        disabled={busy || (!running && cannotStart(run))}
        onClick={running ? onStop : onStart}
      >
        <Icon aria-hidden="true" />
        {label}
      </Button>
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
