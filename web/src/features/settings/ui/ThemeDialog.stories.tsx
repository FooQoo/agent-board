import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { useTranslation } from 'react-i18next';
import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
import { modalDocsParameters } from '../../../../.storybook/support/modal-docs';
import type { Theme } from '../../../shared/theme';
import { ThemeDialog } from './ThemeDialog';
import { isAccent, isMode } from './themeChoice';

/** The caller's side: it holds the chosen theme and names it, as the settings dialog does. */
function Harness(args: Parameters<typeof ThemeDialog>[0]) {
  const { t } = useTranslation();
  const [theme, setTheme] = useState<Theme>(args.theme);
  const themeName = (value: Theme) =>
    t('settings.themeName', {
      mode: t(`settings.${value.mode}`),
      color: t(`settings.colors.${value.accent}`),
    });
  return (
    <ThemeDialog
      {...args}
      theme={theme}
      themeName={themeName}
      onChoose={(value) => {
        const [mode, accent] = value.split('-');
        if (isMode(mode) && isAccent(accent)) setTheme({ mode, accent });
        args.onChoose(value);
      }}
    />
  );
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
    onChoose: fn(),
    onClose: fn(),
  },
  render: (args) => <Harness {...args} />,
} satisfies Meta<typeof ThemeDialog>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The 24 choices in one dialog: the chosen one has the focus, a choice applies at once, and there is no OK button. */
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
    await expect(args.onChoose).toHaveBeenCalledWith('dark-purple');
    await expect(dialog).toHaveTextContent('Dark Purple');
    await expect(within(dialog).queryByRole('button', { name: /^(OK|Cancel)$/ })).toBeNull();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
    await expect(args.onClose).toHaveBeenCalled();
  },
};

/** Layered over another dialog, it adds no second scrim. */
export const Layered: Story = {
  args: { layered: true },
  play: async () => {
    const overlay = document.querySelector('[data-slot="dialog-overlay"]');
    await expect(overlay).toHaveClass('dialog-overlay--layered');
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
