import type { PlanProject } from '../../../features/versions/ui/PlanContext';
import type { Summary } from '../../../shared/data/api';

/**
 * The versions the phone's cards show their tag from, and the rows the card detail plans a task
 * with. Without `enabled` (the demo's sample data, a story) no card shows a tag, and the detail
 * cannot plan.
 */
export function planProject(enabled: boolean, summary: Summary | null): PlanProject | null {
  if (!enabled || summary === null) return null;
  return { versions: summary.project.versions, release: summary.project.releaseVersion };
}
