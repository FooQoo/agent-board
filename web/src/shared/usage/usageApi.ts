import { getJson, projectPath } from '../api/http';
import type { ProjectId } from '../model/types';
import type { EpicUsage, TaskUsage } from './types';

/** `GET …/tasks/{id}/usage`: the card's total and one entry for each of its runs. */
export function readTaskUsage(projectId: ProjectId, taskId: number): Promise<TaskUsage> {
  return getJson<TaskUsage>(`${projectPath(projectId)}/tasks/${taskId}/usage`);
}

/** `GET …/epics/{id}/usage`: the epic's cards, its own run, and both together. */
export function readEpicUsage(projectId: ProjectId, epicId: string): Promise<EpicUsage> {
  return getJson<EpicUsage>(`${projectPath(projectId)}/epics/${encodeURIComponent(epicId)}/usage`);
}
