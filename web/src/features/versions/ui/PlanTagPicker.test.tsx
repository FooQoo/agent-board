import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '../../../shared/i18n';
import { PlannedVersionChangedError, type VersionChoice } from '../api/versions';
import { PlanContext, type PlanProject } from './PlanContext';
import { useState } from 'react';
import { useExclusiveModal } from '../../../shared/lib/modals/useExclusiveModal';
import { resetModalSwitch } from '../../../shared/lib/modals/modalSwitch';
import { PlanSheetHost } from './PlanSheetHost';
import { PlanTagPicker } from './PlanTagPicker';

afterEach(() => {
  cleanup();
  resetModalSwitch();
});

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
  it('shows the tag alone, without a chooser frame or a down arrow', () => {
    picker();
    const button = screen.getByRole('button', { name: 'Planned version: v1.8.0' });
    expect(button.className).toBe('ver-tag-pick');
    expect(button.querySelector('.picker-button__chevron')).toBeNull();
    expect(button.querySelectorAll('svg')).toHaveLength(1);
    expect(button.querySelector('.ver-tag')?.getAttribute('data-kind')).toBe('release');
  });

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
    expect(
      await screen.findByText(/Another change set the planned version to v1\.9\.0/),
    ).toBeTruthy();
  });

  it('says a failed save was not kept', async () => {
    picker({
      onSave: vi.fn(async () => {
        throw new Error('offline');
      }),
    });
    await choose('v1.8.0', /v1\.9\.0/);
    expect((await screen.findByRole('status')).textContent).toBe(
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

  it('closes the card detail it sits in when the sheet opens, and does not reopen it', async () => {
    const onSave = vi.fn(async (_choice: VersionChoice, _expected: string | null) => undefined);
    // A stand-in for the phone's card detail sheet: an exclusive drawer holding the picker.
    function Detail() {
      const [open, setOpen] = useState(true);
      useExclusiveModal(open, { onClose: () => setOpen(false) });
      return open ? (
        <section aria-label="Card detail">
          <PlanTagPicker planned="v1.8.0" onSave={onSave} />
        </section>
      ) : null;
    }
    render(
      <PlanContext.Provider value={PROJECT}>
        <PlanSheetHost>
          <Detail />
        </PlanSheetHost>
      </PlanContext.Provider>,
    );
    await userEvent.click(screen.getByRole('button', { name: 'Planned version: v1.8.0' }));
    expect(await screen.findByRole('radio', { name: /v1\.9\.0/ })).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Card detail' })).toBeNull();
    await userEvent.click(screen.getByRole('radio', { name: /v1\.9\.0/ }));
    expect(onSave).toHaveBeenCalledWith({ choice: 'named', version: 'v1.9.0' }, 'v1.8.0');
    expect(screen.queryByRole('radio')).toBeNull();
    expect(screen.queryByRole('region', { name: 'Card detail' })).toBeNull();
  });
});
