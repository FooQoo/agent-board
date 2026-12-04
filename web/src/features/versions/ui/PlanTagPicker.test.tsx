import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '../../../shared/i18n';
import { PlannedVersionChangedError, type VersionChoice } from '../api/versions';
import { PlanContext, type PlanProject } from './PlanContext';
import { PlanTagPicker } from './PlanTagPicker';

afterEach(cleanup);

const PROJECT: PlanProject = { versions: ['v1.8.0', 'v1.9.0'], release: 'v1.8.0' };

function picker({
  planned = 'v1.8.0',
  disabled = false,
  project = PROJECT,
  onSave = vi.fn(async (_choice: VersionChoice, _expected: string | null) => undefined),
}: {
  planned?: string | null;
  disabled?: boolean;
  project?: PlanProject | null;
  onSave?: (choice: VersionChoice, expected: string | null) => Promise<unknown>;
} = {}) {
  render(
    <PlanContext.Provider value={project}>
      <PlanTagPicker planned={planned} disabled={disabled} onSave={onSave} />
    </PlanContext.Provider>,
  );
  return { onSave };
}

async function choose(from: string, name: string | RegExp) {
  await userEvent.click(screen.getByRole('button', { name: `Planned version: ${from}` }));
  await userEvent.click(await screen.findByRole('radio', { name }));
}

describe('the planned version of the phone card detail', () => {
  it('saves a version of the list at once, over the version the tag showed', async () => {
    const { onSave } = picker();
    await choose('v1.8.0', /v1\.9\.0/);
    expect(onSave).toHaveBeenCalledWith({ choice: 'named', version: 'v1.9.0' }, 'v1.8.0');
  });

  it('takes the task back to unplanned', async () => {
    const { onSave } = picker();
    await choose('v1.8.0', 'Unplanned');
    expect(onSave).toHaveBeenCalledWith({ choice: 'unset' }, 'v1.8.0');
  });

  it('saves nothing when the version the task has is chosen again', async () => {
    const { onSave } = picker();
    await choose('v1.8.0', /v1\.8\.0/);
    expect(onSave).not.toHaveBeenCalled();
  });

  it('reports the version another change set first', async () => {
    picker({
      planned: null,
      onSave: vi.fn(async () => {
        throw new PlannedVersionChangedError('changed', 'v1.9.0');
      }),
    });
    await choose('Unplanned', /v1\.8\.0/);
    expect((await screen.findByRole('alert')).textContent).toContain('v1.9.0');
  });

  it('says a failed save was not kept', async () => {
    picker({
      onSave: vi.fn(async () => {
        throw new Error('offline');
      }),
    });
    await choose('v1.8.0', /v1\.9\.0/);
    expect((await screen.findByRole('alert')).textContent).toBe(
      'Could not save the planned version.',
    );
  });

  it('holds the plan of a running card', () => {
    picker({ disabled: true });
    expect(
      (screen.getByRole('button', { name: 'Planned version: v1.8.0' }) as HTMLButtonElement)
        .disabled,
    ).toBe(true);
  });

  it('draws nothing on a screen without planning or in a project that never used versions', () => {
    picker({ project: null });
    expect(screen.queryByRole('button')).toBeNull();
    cleanup();
    picker({ planned: null, project: { versions: [], release: null } });
    expect(screen.queryByRole('button')).toBeNull();
  });
});
