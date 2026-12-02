import type { Meta, StoryObj } from '@storybook/react-vite';
import { useTranslation } from 'react-i18next';
import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
import { modalDocsParameters } from '../../../../.storybook/support/modal-docs';
import type { Theme } from '../../../shared/theme';
import { ThemeDialog } from './ThemeDialog';

/** The caller's side: it names the themes, as the settings dialog does. */
function Harness(args: Parameters<typeof ThemeDialog>[0]) {
  const { t } = useTranslation();
  const themeName = (value: Theme) =>
    t('settings.themeName', {
      mode: t(`settings.${value.mode}`),
      color: t(`settings.colors.${value.accent}`),
    });
  return <ThemeDialog {...args} themeName={themeName} />;
}

const meta = {
  title: 'Settings/ThemeDialog',
  component: ThemeDialog,
  parameters: { layout: 'fullscreen', ...modalDocsParameters },
  args: {
    kind: 'dialog',
    theme: { mode: 'light', accent: 'blue' },
    themeName: () => '',
    saveError: false,
    onSave: fn(async () => true),
    onClose: fn(),
  },
  render: (args) => <Harness {...args} />,
} satisfies Meta<typeof ThemeDialog>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The 24 choices in one dialog. A choice previews the theme and Save hands it over. */
export const Dialog: Story = {
  play: async ({ args }) => {
    const view = within(document.body);
    const dialog = await view.findByRole('dialog', { name: 'Color theme' });
    await expect(within(dialog).getAllByRole('radio')).toHaveLength(24);
    await waitFor(() =>
      expect(within(dialog).getByRole('radio', { name: 'Light Blue' })).toHaveFocus(),
    );
    await expect(dialog).toHaveTextContent('Light Blue');
    await userEvent.click(within(dialog).getByRole('radio', { name: 'Dark Purple' }));
    await expect(dialog).toHaveTextContent('Dark Purple');
    await expect(document.documentElement).toHaveAttribute('data-mode', 'dark');
    await expect(document.documentElement).toHaveAttribute('data-accent', 'purple');
    await expect(args.onSave).not.toHaveBeenCalled();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Save' }));
    await expect(args.onSave).toHaveBeenCalledWith({ mode: 'dark', accent: 'purple' });
    await waitFor(() => expect(args.onClose).toHaveBeenCalled());
  },
};

/** Cancel closes the dialog and saves nothing. */
export const Cancel: Story = {
  play: async ({ args }) => {
    const view = within(document.body);
    const dialog = await view.findByRole('dialog', { name: 'Color theme' });
    await userEvent.click(within(dialog).getByRole('radio', { name: 'Dark Teal' }));
    await userEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    await expect(args.onClose).toHaveBeenCalled();
    await expect(args.onSave).not.toHaveBeenCalled();
  },
};

/** The same choices in the bottom sheet of the phone. */
export const PhoneSheet: Story = {
  args: { kind: 'sheet' },
  globals: { width: 'phone-375' },
  play: async () => {
    const view = within(document.body);
    const sheet = await view.findByRole('dialog', { name: 'Color theme' });
    await expect(within(sheet).getAllByRole('radio')).toHaveLength(24);
    await userEvent.click(within(sheet).getByRole('radio', { name: 'Dark Teal' }));
    await expect(sheet).toHaveTextContent('Dark Teal');
  },
};

/** The dark theme in Japanese. */
export const DarkJapanese: Story = {
  args: { theme: { mode: 'dark', accent: 'pink' } },
  globals: { locale: 'ja', mode: 'dark', accent: 'pink' },
  play: async () => {
    const view = within(document.body);
    const dialog = await view.findByRole('dialog', { name: 'カラーテーマ' });
    await expect(dialog).toHaveTextContent('ダーク・ピンク');
    await waitFor(() => {
      expect(within(dialog).getByRole('button', { name: 'キャンセル' })).toBeVisible();
      expect(within(dialog).getByRole('button', { name: /^保存$/ })).toBeVisible();
    });
  },
};

/** A failed save shows in this dialog, where the choice was made. */
export const StorageFailure: Story = {
  args: { saveError: true },
  play: async () => {
    const view = within(document.body);
    await expect(await view.findByRole('alert')).toBeInTheDocument();
  },
};
