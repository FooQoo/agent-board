import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '../../../shared/i18n';
import type { PendingSave } from '../../../shared/ui/editor/planField';
import { PlannedVersionChangedError } from '../api/versions';
import { PlannedVersionPicker } from './PlannedVersionPicker';

afterEach(cleanup);

/** Renders the picker and returns the pending change the editor would run when it saves. */
function picker(props: Partial<Parameters<typeof PlannedVersionPicker>[0]> = {}) {
  let pending: PendingSave | null = null;
  const onPending = vi.fn((next: PendingSave | null) => {
    pending = next;
  });
  const onSave = vi.fn(async () => undefined);
  render(
    <PlannedVersionPicker
      taskId={7}
      planned={null}
      release="v1.8.0"
      versions={['v1.8.0', 'v1.9.0']}
      onSave={onSave}
      onPending={onPending}
      {...props}
    />,
  );
  return { onSave, onPending, pending: () => pending };
}

/** Opens the select, as a click on its button does, so its options can be chosen. */
async function openSelect() {
  await userEvent.click(screen.getByRole('button', { name: /^Planned version:/ }));
}

/** Chooses an option of the select. */
async function choose(name: string | RegExp) {
  await openSelect();
  await userEvent.click(await screen.findByRole('radio', { name }));
}

describe('the planned version field of the task editor', () => {
  it('is one select that shows the planned version, with no separate release radio or note', async () => {
    picker({ planned: 'v1.9.0' });
    expect(screen.getByRole('button', { name: 'Planned version: v1.9.0' })).toBeTruthy();
    expect(screen.queryByRole('radio')).toBeNull();
    expect(screen.queryByText(/release version/i)).toBeNull();
  });

  it('offers the versions, the release version among them with a star, and none', async () => {
    picker();
    await openSelect();
    expect(await screen.findByRole('radio', { name: /v1\.8\.0/ })).toBeTruthy();
    expect(screen.getByRole('radio', { name: /v1\.9\.0/ })).toBeTruthy();
    expect(screen.getByRole('radio', { name: 'Unplanned' })).toBeTruthy();
    expect(screen.getByTitle('Release version').textContent).toBe('\u2605');
  });

  it('lists the release version even when the project list lacks it', async () => {
    picker({ release: 'v2.0.0', versions: ['v1.9.0'] });
    await openSelect();
    expect(await screen.findByRole('radio', { name: /v2\.0\.0/ })).toBeTruthy();
  });

  it('has nothing to save until the person changes the choice', async () => {
    const { onPending, pending } = picker({ planned: 'v1.9.0' });
    expect(onPending).not.toHaveBeenCalled();
    await choose('Unplanned');
    expect(pending()).not.toBeNull();
    // Choosing the saved value again takes the change back.
    await choose(/v1\.9\.0/);
    expect(pending()).toBeNull();
  });

  it('saves over the value it shows, with the choice made', async () => {
    const { onSave, pending } = picker({ planned: 'v1.9.0' });
    // The release version is saved as the version it names.
    await choose(/v1\.8\.0/);
    await pending()?.();
    expect(onSave).toHaveBeenCalledWith({ choice: 'named', version: 'v1.8.0' }, 'v1.9.0');
    await choose('Unplanned');
    await pending()?.();
    expect(onSave).toHaveBeenLastCalledWith({ choice: 'unset' }, 'v1.9.0');
  });

  it('sends a named version', async () => {
    const { onSave, pending } = picker();
    await choose(/v1\.9\.0/);
    await pending()?.();
    expect(onSave).toHaveBeenCalledWith({ choice: 'named', version: 'v1.9.0' }, null);
  });

  it('reports a conflict with the newer value, reads the board again and rejects the save', async () => {
    const onSave = vi.fn(async () => {
      throw new PlannedVersionChangedError('changed', 'v1.9.0');
    });
    const onRefetch = vi.fn();
    const { pending } = picker({ onSave, onRefetch });
    await choose(/v1\.8\.0/);
    await expect(pending()?.()).rejects.toBeInstanceOf(PlannedVersionChangedError);
    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toContain('v1.9.0');
    expect(alert.textContent).toContain('was not saved');
    expect(onRefetch).toHaveBeenCalledTimes(1);
    // Nothing was written again: the person has to decide and save once more.
    expect(onSave).toHaveBeenCalledTimes(1);
  });

  it('saves over the newer value only after the person saves again', async () => {
    const onSave = vi
      .fn<(choice: unknown, expected: string | null) => Promise<void>>()
      .mockRejectedValueOnce(new PlannedVersionChangedError('changed', 'v1.9.0'))
      .mockResolvedValue(undefined);
    const { pending } = picker({ onSave });
    await choose(/v1\.8\.0/);
    await expect(pending()?.()).rejects.toBeInstanceOf(PlannedVersionChangedError);
    expect(onSave).toHaveBeenLastCalledWith({ choice: 'named', version: 'v1.8.0' }, null);
    // The message named v1.9.0: saving again is a deliberate replacement of it.
    await pending()?.();
    expect(onSave).toHaveBeenLastCalledWith({ choice: 'named', version: 'v1.8.0' }, 'v1.9.0');
  });

  it('does not renew the expected value when the board updates by itself', async () => {
    const { onSave, pending } = picker();
    await choose(/v1\.9\.0/);
    // Another change planned the task meanwhile and the board showed it: the choice still saves over
    // what the person saw, so the server refuses it instead of replacing the newer value silently.
    await pending()?.();
    expect(onSave).toHaveBeenLastCalledWith({ choice: 'named', version: 'v1.9.0' }, null);
  });

  it('reports a failed save', async () => {
    const { pending } = picker({
      onSave: vi.fn(async () => {
        throw new Error('network');
      }),
    });
    await choose(/v1\.9\.0/);
    await expect(pending()?.()).rejects.toThrow('network');
    expect((await screen.findByRole('alert')).textContent).toContain('Could not save');
  });

  it('keeps versions named like the controls apart from the controls', async () => {
    const { onSave, pending } = picker({
      versions: ['v1.8.0', '__none__', 'c:release'],
      planned: '__none__',
    });
    // The task is planned for the version named "__none__", not unplanned.
    expect(screen.getByRole('button', { name: 'Planned version: __none__' })).toBeTruthy();
    await openSelect();
    expect(
      (await screen.findByRole('radio', { name: '__none__' })).getAttribute('aria-checked'),
    ).toBe('true');
    await userEvent.click(screen.getByRole('radio', { name: 'c:release' }));
    await pending()?.();
    expect(onSave).toHaveBeenLastCalledWith({ choice: 'named', version: 'c:release' }, '__none__');
  });
});
