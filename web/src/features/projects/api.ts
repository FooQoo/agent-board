import type { ProjectList } from '../../shared/model/types';
import { getJson } from '../../shared/api/http';

export function fetchProjects(): Promise<ProjectList> {
  return getJson<ProjectList>('/api/projects');
}
