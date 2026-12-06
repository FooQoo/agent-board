import type { ProjectId, Task } from '../../../shared/api/contracts';
import { HttpError } from '../../../shared/api/errors';
import { projectPath, writeJson } from '../../../shared/api/http';

/** The project's versions and the release version: `GET .../versions`. */
export interface ProjectVersions {
  versions: string[];
  releaseVersion: string | null;
}

/** Which version to plan: a version the project lists, its release version, or none. */
export type VersionChoice =
  | { choice: 'named'; version: string }
  | { choice: 'release' }
  | { choice: 'unset' };

/** Which of the checked tasks an epic-wide change touches. */
export type EpicVersionScope = 'unplanned-only' | 'all';

/** Why the server left a task of an epic-wide change alone. */
export type SkipReason = 'archived' | 'done' | 'planned';

export interface EpicVersionResult {
  changed: number[];
  unchanged: number[];
  skipped: number[];
  /** The reason for each skipped task, by task ID. */
  skippedReasons: Record<string, SkipReason>;
  /** True when nothing was written: `changed` is what would change. */
  dryRun: boolean;
}

/** The task's planned version is no longer what the page showed; `current` is what it is now. */
export class PlannedVersionChangedError extends HttpError {
  constructor(
    message: string,
    readonly current: string | null,
    source?: HttpError,
  ) {
    super(message, source?.status ?? 409, source?.code ?? 'planned_version_changed', {
      reason: source?.reason,
      detail: source?.detail,
      body: source?.body,
      cause: source,
    });
  }
}

const send = <T>(method: 'POST' | 'PUT', path: string, value: unknown): Promise<T> =>
  writeJson<T>(method, path, value);

/** Lists a version. Listing one that is listed changes nothing (`changed: false`). */
export function addVersion(projectId: ProjectId, name: string) {
  return send<ProjectVersions & { changed: boolean }>(
    'POST',
    `${projectPath(projectId)}/versions`,
    {
      name,
    },
  );
}

/** Sets the release version, or clears it with `null`. A version not yet listed is listed. */
export function setReleaseVersion(projectId: ProjectId, version: string | null) {
  return send<ProjectVersions & { changed: boolean }>(
    'PUT',
    `${projectPath(projectId)}/versions/release`,
    { version },
  );
}

/**
 * Sets one task's planned version as a person. `expected` is the planned version the page showed
 * (`null` for none): a task that has another one now is refused, nothing is written, and
 * `PlannedVersionChangedError` names the planned version it is now. Without `expected` the choice is saved
 * over the latest file.
 */
export async function setTaskPlannedVersion(
  projectId: ProjectId,
  id: number,
  choice: VersionChoice,
  expected?: string | null,
) {
  const body: Record<string, unknown> = { ...choice };
  if (expected !== undefined) body.expectedPlannedVersion = expected;
  try {
    return await send<{ task: Task; changed: boolean }>(
      'PUT',
      `${projectPath(projectId)}/tasks/${id}/planned-version`,
      body,
    );
  } catch (cause) {
    if (cause instanceof HttpError && cause.code === 'planned_version_changed') {
      const current = (cause.body as { currentPlannedVersion?: unknown } | null)
        ?.currentPlannedVersion;
      throw new PlannedVersionChangedError(
        cause.message,
        typeof current === 'string' ? current : null,
        cause,
      );
    }
    throw cause;
  }
}

/**
 * Sets the planned version of the tasks of an epic that the person left checked. Done and
 * archived tasks are always skipped. With `dryRun` nothing is written, so the answer previews
 * the change.
 */
export function setEpicPlannedVersion(
  projectId: ProjectId,
  epicId: string,
  input: {
    choice: VersionChoice;
    scope: EpicVersionScope;
    taskIds: readonly number[];
    dryRun?: boolean;
  },
) {
  return send<EpicVersionResult>(
    'POST',
    `${projectPath(projectId)}/epics/${epicId}/planned-version`,
    {
      ...input.choice,
      scope: input.scope,
      taskIds: input.taskIds,
      dryRun: input.dryRun ?? false,
    },
  );
}
