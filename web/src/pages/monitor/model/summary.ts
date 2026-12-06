import { type Summary, toTaskSummary } from '../../../shared/data/api';
import type { MonitorTask } from '../contracts';

/** The monitor's cards for one project, drawn from its Summary alone, as the PC board draws them. */
export function monitorTasksOf(summary: Summary): MonitorTask[] {
  return summary.tasks.map((task) => ({
    projectId: summary.project.id,
    projectName: summary.project.name,
    task: toTaskSummary(task, summary.epics),
  }));
}
