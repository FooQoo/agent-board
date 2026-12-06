import { HttpError, projectPath, request } from '../../shared/api/http';
import { parseProjectMode, type ModeKind, type ProjectMode, type Schedule } from './model';

const url = (projectId: string) => `${projectPath(projectId)}/mode`;

async function parse(response: Response): Promise<ProjectMode> {
  const mode = parseProjectMode(await response.json().catch(() => null));
  if (!mode) throw new HttpError('invalid response', response.status, 'unexpected_response');
  return mode;
}

/** The saved mode. Served on the PC and through the remote entrance. */
export async function loadMode(projectId: string) {
  return parse(await request(url(projectId)));
}

/** What a save changes: the manual mode (`auto` forgets it), or the daily window. */
export type ModeChange = { mode: ModeKind | 'auto' } | { schedule: Schedule };

/** Saves one change and returns the saved state. */
export async function saveMode(projectId: string, change: ModeChange) {
  return parse(await request(url(projectId), { method: 'PUT', json: change }));
}
