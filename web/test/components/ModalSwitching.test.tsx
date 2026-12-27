import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SettingsDialog } from '../../src/features/settings/ui/SettingsDialog';
import { BulkArchiveDialog } from '../../src/features/tasks/archive/BulkArchiveDialog';
import { selectLocale } from '../../src/shared/i18n';
import { resetModalSwitch, switchModal } from '../../src/shared/lib/modals/modalSwitch';
import { makeTask, PROJECT_A } from '../fixtures';

const SAMPLE_TASK = makeTask({ id: 42, title: 'Card task', taskStatus: 'done' });

beforeEach(() => {
  selectLocale('en');
  resetModalSwitch();
  vi.stubGlobal(
    'fetch',
    vi.fn(async () => Response.json({})),
  );
});

afterEach(() => {
  cleanup();
  resetModalSwitch();
  vi.unstubAllGlobals();
  window.localStorage.clear();
});

function PcSwitchHarness({ onConfirmArchive }: { onConfirmArchive?: () => Promise<void> }) {
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [archiveOpen, setArchiveOpen] = useState(false);
  return (
    <>
      <header>
        <button type="button" onClick={() => switchModal(() => setSettingsOpen(true))}>
          Open settings
        </button>
        <button type="button" onClick={() => switchModal(() => setArchiveOpen(true))}>
          Open archive confirm
        </button>
      </header>
      <SettingsDialog open={settingsOpen} onOpenChange={setSettingsOpen} />
      {archiveOpen ? (
        <BulkArchiveDialog
          projectName={PROJECT_A.name}
          targets={[SAMPLE_TASK]}
          saving={false}
          onCancel={() => setArchiveOpen(false)}
          onConfirm={async () => {
            await onConfirmArchive?.();
            setArchiveOpen(false);
          }}
        />
      ) : null}
    </>
  );
}

// Trigger a modal switch without firing a pointerdown outside the active Radix backdrop.
const clickHeader = (name: string) => {
  fireEvent.click(screen.getByRole('button', { name, hidden: true }));
};

describe('PC modal switching', () => {
  it('closes the previous modal for a standalone confirmation and runs confirm cleanly', async () => {
    const onConfirmArchive = vi.fn(async () => undefined);
    render(<PcSwitchHarness onConfirmArchive={onConfirmArchive} />);

    clickHeader('Open settings');
    await screen.findByRole('dialog', { name: 'Settings' });

    clickHeader('Open archive confirm');
    const archiveDialog = await screen.findByRole('dialog', { name: /Archive/ });
    expect(screen.getAllByRole('dialog')).toHaveLength(1);
    expect(screen.queryByRole('dialog', { name: 'Settings' })).toBeNull();
    await userEvent.click(within(archiveDialog).getByRole('button', { name: /^Archive / }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(onConfirmArchive).toHaveBeenCalledTimes(1);
    expect(document.activeElement?.tagName).toBe('BUTTON');
  });
});
