import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { expect, fn, userEvent, within } from 'storybook/test';
import { PlannedVersionChangedError, type VersionChoice } from '../api/versions';
import { PlanContext, PlanTag } from './PlanContext';
import { PlanTagPicker } from './PlanTagPicker';
import { VersionTag } from './VersionTag';

const meta = {
  title: 'Versions/Parts',
  parameters: { layout: 'centered' },
} satisfies Meta;

export default meta;
type Story = StoryObj<typeof meta>;

/** The three looks of a card's planned-version tag. */
export const VersionTagStates: Story = {
  render: () => (
    <div style={{ display: 'flex', gap: 8 }}>
      <VersionTag planned="v1.9.0" release="v1.8.0" />
      <VersionTag planned="v1.8.0" release="v1.8.0" />
      <VersionTag planned={null} release="v1.8.0" />
    </div>
  ),
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(view.getByText('v1.9.0')).toBeVisible();
    await expect(view.getByText('Release version')).toBeVisible();
    await expect(view.getByText('Unplanned')).toBeVisible();
  },
};

/**
 * The phone's card detail plans the task from its tag: the sheet lists the versions and Unplanned,
 * and a choice is saved at once over the version the tag showed.
 */
export const PlanTagPickerSheet: Story = {
  render: function Render() {
    const [planned, setPlanned] = useState<string | null>('v1.8.0');
    const save = fn(async (choice: VersionChoice) => {
      setPlanned(choice.choice === 'named' ? choice.version : null);
    });
    return (
      <PlanContext.Provider value={{ versions: ['v1.8.0', 'v1.9.0'], release: 'v1.8.0' }}>
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, maxWidth: 320 }}>
          <PlanTagPicker planned={planned} onSave={save} />
        </div>
      </PlanContext.Provider>
    );
  },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    const page = within(canvasElement.ownerDocument.body);
    await userEvent.click(view.getByRole('button', { name: 'Planned version: v1.8.0' }));
    await userEvent.click(await page.findByRole('radio', { name: /v1\.9\.0/ }));
    await expect(
      await view.findByRole('button', { name: 'Planned version: v1.9.0' }),
    ).toBeVisible();
    await userEvent.click(view.getByRole('button', { name: 'Planned version: v1.9.0' }));
    await userEvent.click(await page.findByRole('radio', { name: 'Unplanned' }));
    await expect(
      await view.findByRole('button', { name: 'Planned version: Unplanned' }),
    ).toBeVisible();
  },
};

/** A refused save leaves the tag as it was, and a notice says which version the task has now. */
export const PlanTagPickerConflict: Story = {
  render: () => (
    <PlanContext.Provider value={{ versions: ['v1.8.0', 'v1.9.0'], release: 'v1.8.0' }}>
      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, maxWidth: 320 }}>
        <PlanTagPicker
          planned={null}
          onSave={fn(async () => {
            throw new PlannedVersionChangedError('changed', 'v1.9.0');
          })}
        />
      </div>
    </PlanContext.Provider>
  ),
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    const page = within(canvasElement.ownerDocument.body);
    await userEvent.click(view.getByRole('button', { name: 'Planned version: Unplanned' }));
    await userEvent.click(await page.findByRole('radio', { name: /v1\.8\.0/ }));
    await expect(
      await page.findByText(/Another change set the planned version to v1\.9\.0/),
    ).toBeVisible();
  },
};

/** The phone's read-only tag appears only where a screen provides the project's versions. */
export const PlanTagInContext: Story = {
  render: () => (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
      <PlanContext.Provider value={{ versions: ['v1.8.0'], release: 'v1.8.0' }}>
        <div data-testid="with">
          <PlanTag planned="v1.8.0" />
        </div>
      </PlanContext.Provider>
      <div data-testid="without">
        <PlanTag planned="v1.8.0" />
      </div>
    </div>
  ),
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(within(view.getByTestId('with')).getByText('v1.8.0')).toBeVisible();
    await expect(within(view.getByTestId('without')).queryByText('v1.8.0')).toBeNull();
  },
};
