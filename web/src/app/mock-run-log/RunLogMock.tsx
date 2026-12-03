import { type ComponentProps, useEffect } from 'react';
import { RunLogDialog } from '../../features/tasks/runlog/RunLogDialog';
import './run-log-mock.css';

/** How the mock lays the run log out: today's dialog, or one of the full-window plans. */
export type RunLogPlan = 'today' | 'full' | 'measure';

/**
 * The product's run log, unchanged, with the mock's layout switched on by an attribute on the root
 * element. Fixed data only: the stories pass the samples the product's own stories use.
 */
export function RunLogMock({
  plan,
  ...dialog
}: { plan: RunLogPlan } & ComponentProps<typeof RunLogDialog>) {
  useEffect(() => {
    const root = document.documentElement;
    if (plan === 'today') delete root.dataset.mockRunlog;
    else root.dataset.mockRunlog = plan;
    return () => {
      delete root.dataset.mockRunlog;
    };
  }, [plan]);
  return <RunLogDialog {...dialog} />;
}
