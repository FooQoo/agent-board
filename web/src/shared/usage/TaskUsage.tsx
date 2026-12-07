import { useTranslation } from 'react-i18next';
import { formatDateTime } from '../lib/time/formatTime';
import type { ProjectId } from '../model/types';
import type { RunUsage, TaskUsage } from './types';
import { UsageRetry } from './UsageRetry';
import { UsageTotal } from './UsageTotal';
import { useTaskUsage, type UsageState } from './useUsage';
import { useUsageText } from './useUsageText';

/** One line of the per-run list: the run, when it began, and what it used (or that it reported nothing). */
function RunRow({ run }: { run: RunUsage }) {
  const { t } = useTranslation();
  const text = useUsageText();
  return (
    <li className="flex flex-wrap items-baseline gap-x-3 gap-y-0.5 text-xs" data-run={run.run}>
      <span className="font-medium text-foreground">{t('usage.runNumber', { run: run.run })}</span>
      <span className="text-muted-foreground">{formatDateTime(run.startedAt)}</span>
      <span className="min-w-0 break-words text-muted-foreground">
        {run.usage ? text.headline(run.usage) : t('usage.notRecorded')}
      </span>
    </li>
  );
}

/**
 * The usage of a card, drawn at the top of the History tab: the total always, and the runs behind
 * it in a disclosure that is closed. A card that never ran draws nothing, not an empty box.
 */
export function TaskUsageView({
  state,
  onRetry,
}: {
  state: UsageState<TaskUsage>;
  onRetry?: () => void;
}) {
  const { t } = useTranslation();
  if (state.status === 'loading') return null;
  if (state.status === 'error')
    return (
      <div className="mb-3">
        <UsageRetry message={t('usage.failed')} onRetry={onRetry} />
      </div>
    );
  const { usage, runs } = state.data;
  if (usage === null && runs.length === 0) return null;
  return (
    <section
      className="mb-3 flex flex-col gap-2 rounded-lg border border-border px-3 py-2"
      aria-label={t('usage.title')}
      data-usage="task"
    >
      <UsageTotal label={t('usage.total')} usage={usage} heading />
      {state.refreshFailed && <UsageRetry message={t('usage.refreshFailed')} onRetry={onRetry} />}
      {runs.length > 0 && (
        <details className="text-xs">
          <summary className="cursor-pointer text-muted-foreground">
            {t('usage.perRun', { count: runs.length })}
          </summary>
          <ul className="m-0 mt-1.5 flex list-none flex-col gap-1.5 p-0">
            {[...runs]
              .sort((a, b) => b.run - a.run)
              .map((run) => (
                <RunRow key={run.workId} run={run} />
              ))}
          </ul>
        </details>
      )}
    </section>
  );
}

/** Reads the card's usage while its tab is shown, and again when `refreshKey` changes. */
export function TaskUsageSection({
  projectId,
  taskId,
  active,
  refreshKey,
}: {
  projectId: ProjectId;
  taskId: number;
  active: boolean;
  refreshKey: unknown;
}) {
  const usage = useTaskUsage(projectId, taskId, refreshKey, active);
  return <TaskUsageView state={usage} onRetry={usage.retry} />;
}
