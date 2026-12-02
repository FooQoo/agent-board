import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
import type { PendingSave } from '../../../shared/ui/editor/planField';
import { type EpicVersionResult, PlannedVersionChangedError } from '../api/versions';
import { EpicPlanField } from './EpicPlanField';
import { PlannedVersionPicker } from './PlannedVersionPicker';

const meta = {
  title: 'Versions/Fields',
  parameters: { layout: 'padded' },
  // The fields live in the narrow right column of the editors.
  decorators: [
    (Story) => (
      <div style={{ width: 300 }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta;

export default meta;
type Story = StoryObj<typeof meta>;

/** The change the picker last reported through `onPending`. */
let pending: PendingSave | null = null;
const refetch = fn();

const pickerArgs = {
  taskId: 7,
  planned: null,
  release: 'v1.8.0',
  versions: ['v1.8.0', 'v1.9.0'],
};

/** One select, as the header's version filter: the release version is an option among the versions. */
export const PickerSelect: Story = {
  render: () => (
    <PlannedVersionPicker {...pickerArgs} onSave={fn(async () => undefined)} onPending={fn()} />
  ),
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await userEvent.click(view.getByRole('button', { name: 'Planned version: Unplanned' }));
    const list = within(document.body);
    const release = await list.findByRole('radio', { name: /v1\.8\.0/ });
    // The chooser fades in.
    await waitFor(() => expect(release).toBeVisible());
    await expect(list.getByRole('radio', { name: 'v1.9.0' })).toBeVisible();
    await expect(list.getByRole('radio', { name: 'Unplanned' })).toBeChecked();
  },
};

/** Without a release version the list holds the project's versions and Unplanned only. */
export const PickerNoRelease: Story = {
  render: () => (
    <PlannedVersionPicker
      {...pickerArgs}
      release={null}
      onSave={fn(async () => undefined)}
      onPending={fn()}
    />
  ),
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await userEvent.click(view.getByRole('button', { name: 'Planned version: Unplanned' }));
    const first = await within(document.body).findByRole('radio', { name: 'v1.8.0' });
    await waitFor(() => expect(first).toBeVisible());
  },
};

/** A change made elsewhere refuses the save: the newer value is shown and the board is read again. */
export const PickerConflict: Story = {
  render: () => (
    <PlannedVersionPicker
      {...pickerArgs}
      onSave={async () => {
        throw new PlannedVersionChangedError('changed', 'v1.9.0');
      }}
      onRefetch={refetch}
      onPending={(next) => {
        pending = next;
      }}
    />
  ),
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    refetch.mockClear();
    await userEvent.click(view.getByRole('button', { name: /^Planned version:/ }));
    await userEvent.click(await within(document.body).findByRole('radio', { name: /v1\.8\.0/ }));
    await expect(pending).not.toBeNull();
    await expect((pending as PendingSave | null)?.()).rejects.toBeInstanceOf(
      PlannedVersionChangedError,
    );
    await expect(await view.findByRole('alert')).toHaveTextContent('v1.9.0');
    await expect(refetch).toHaveBeenCalledTimes(1);
  },
};

const result: EpicVersionResult = {
  changed: [1, 2],
  unchanged: [],
  skipped: [3],
  skippedReasons: { '3': 'done' },
  dryRun: false,
};

const epicArgs = { release: 'v1.8.0' as string | null, versions: ['v1.8.0', 'v1.9.0'] };

export const EpicDefaultNoChange: Story = {
  render: () => <EpicPlanField {...epicArgs} apply={fn(async () => result)} onPending={fn()} />,
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(
      view.getByRole('button', { name: 'Planned version of the epic: No change' }),
    ).toBeVisible();
  },
};

export const EpicDropdownOpen: Story = {
  render: () => <EpicPlanField {...epicArgs} apply={fn(async () => result)} onPending={fn()} />,
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('button'));
    const list = within(document.body);
    await expect(await list.findByRole('radio', { name: 'No change' })).toBeChecked();
    const release = list.getByRole('radio', { name: 'Release version (v1.8.0)' });
    await waitFor(() => expect(release).toBeVisible());
    await expect(list.getByRole('radio', { name: 'v1.9.0' })).toBeVisible();
    await expect(list.getByRole('radio', { name: 'Leave unplanned' })).toBeVisible();
  },
};

export const EpicPickingAVersion: Story = {
  render: () => <EpicPlanField {...epicArgs} apply={fn(async () => result)} onPending={fn()} />,
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('button'));
    await userEvent.click(await within(document.body).findByRole('radio', { name: 'v1.9.0' }));
    await expect(
      within(canvasElement).getByRole('button', { name: 'Planned version of the epic: v1.9.0' }),
    ).toBeVisible();
  },
};

export const EpicReleaseUnavailable: Story = {
  render: () => (
    <EpicPlanField {...epicArgs} release={null} apply={fn(async () => result)} onPending={fn()} />
  ),
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('button'));
    await expect(
      await within(document.body).findByRole('radio', { name: /^Release version/ }),
    ).toBeDisabled();
  },
};

/** On a phone the choices open as a bottom sheet, in Japanese and dark. */
export const PickerPhoneSheetJapaneseDark: Story = {
  render: () => (
    <PlannedVersionPicker {...pickerArgs} onSave={fn(async () => undefined)} onPending={fn()} />
  ),
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('button'));
    await expect(await within(document.body).findAllByRole('radio')).toHaveLength(3);
  },
};

/** The epic's choice on a phone, as a sheet. */
export const EpicPhoneSheet: Story = {
  render: () => <EpicPlanField {...epicArgs} apply={fn(async () => result)} onPending={fn()} />,
  globals: { width: 'phone-375' },
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('button'));
    await expect(await within(document.body).findAllByRole('radio')).toHaveLength(4);
  },
};
