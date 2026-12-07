import type { TFunction } from 'i18next';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { HttpError } from '../../../shared/api/errors';
import type { ProjectId } from '../../../shared/model/types';
import { deleteTask, moveFailureNotice, TaskStatusChangedError } from './lifecycle';

const t = ((key: string, options?: object) =>
  `${key}${options ? JSON.stringify(options) : ''}`) as unknown as TFunction;

describe('moveFailureNotice', () => {
  it('shows the reason the server gave for a refused move', () => {
    const reason = 'Only a Todo card that has not been started can go back to the Backlog.';
    const cause = new HttpError(reason, 400, 'invalid_value');
    expect(moveFailureNotice(cause, t)).toBe(`moveNotice.refused${JSON.stringify({ reason })}`);
  });

  it('names where a task that moved meanwhile is now', () => {
    const cause = new TaskStatusChangedError('changed', 'done');
    expect(moveFailureNotice(cause, t)).toContain('moveNotice.statusChanged');
  });

  it('keeps the generic notice for a server failure, even with a reason', () => {
    const cause = new HttpError('The move was refused.', 500, null);
    expect(moveFailureNotice(cause, t)).toBe('moveNotice.failed');
  });

  it('falls back to the generic notice for anything else', () => {
    expect(moveFailureNotice(new Error('network'), t)).toBe('moveNotice.failed');
  });
});

describe('deleteTask', () => {
  afterEach(() => vi.unstubAllGlobals());

  function refuseWith(code: string) {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => new Response(JSON.stringify({ error: { code } }), { status: 404 })),
    );
  }

  const project = 'a'.repeat(32) as ProjectId;

  it('reads a card that is gone as already deleted', async () => {
    refuseWith('task_not_found');
    expect(await deleteTask(project, 1)).toBe('not_found');
  });

  it('does not read a project that is gone as a deleted card', async () => {
    refuseWith('project_not_found');
    expect(await deleteTask(project, 1)).toBe('failed');
  });
});
