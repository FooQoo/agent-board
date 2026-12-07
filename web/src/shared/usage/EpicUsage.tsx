import { useTranslation } from 'react-i18next';
import type { ProjectId } from '../model/types';
import type { EpicUsage } from './types';
import { UsageRetry } from './UsageRetry';
import { UsageTotal } from './UsageTotal';
import { useEpicUsage, type UsageState } from './useUsage';

/**
 * The usage of an epic: the total, and what its cards and its own run each used. Nothing is drawn
 * until the epic has some usage, so an epic that never ran shows no empty box.
 */
export function EpicUsageView({
  state,
  onRetry,
}: {
  state: UsageState<EpicUsage>;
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
  const { total, cards, run, cardCount } = state.data;
  if (total === null) return null;
  return (
    <section
      className="mb-3 flex flex-col gap-2 rounded-lg border border-border px-3 py-2"
      aria-label={t('usage.title')}
      data-usage="epic"
    >
      <UsageTotal label={t('usage.total')} usage={total} heading />
      {state.refreshFailed && <UsageRetry message={t('usage.refreshFailed')} onRetry={onRetry} />}
      {(cards !== null || run !== null) && (
        <div className="flex flex-col gap-1.5 border-t border-border pt-2">
          {cards !== null && (
            <UsageTotal label={t('usage.cards', { count: cardCount })} usage={cards} />
          )}
          {run !== null && <UsageTotal label={t('usage.epicRun')} usage={run} />}
        </div>
      )}
    </section>
  );
}

/** Reads the epic's usage while `active`, and again when `refreshKey` changes. */
export function EpicUsageSection({
  projectId,
  epicId,
  active = true,
  refreshKey,
}: {
  projectId: ProjectId;
  epicId: string;
  active?: boolean;
  refreshKey?: unknown;
}) {
  const usage = useEpicUsage(projectId, epicId, refreshKey, active);
  return <EpicUsageView state={usage} onRetry={usage.retry} />;
}
