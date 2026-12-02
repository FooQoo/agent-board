import { useRef, useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, userEvent, waitFor, within } from 'storybook/test';
import type { LocaleStorageProvider } from '../../../shared/i18n';
import type { ThemeStorageProvider } from '../../../shared/theme';
import { modalDocsParameters } from '../../../../.storybook/support/modal-docs';
import { SettingsDialog } from './SettingsDialog';

function memoryStorage(): Storage {
  const values = new Map<string, string>();
  return {
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => {
      values.set(key, value);
    },
    removeItem: (key) => {
      values.delete(key);
    },
    clear: () => values.clear(),
    key: (index) => [...values.keys()][index] ?? null,
    get length() {
      return values.size;
    },
  };
}
const localeStorageProvider: LocaleStorageProvider = memoryStorage;
const themeStorageProvider: ThemeStorageProvider = memoryStorage;

function SettingsHarness(args: Parameters<typeof SettingsDialog>[0]) {
  const [open, setOpen] = useState(args.open);
  const opener = useRef<HTMLButtonElement>(null);
  return (
    <>
      <button type="button" ref={opener} onClick={() => setOpen(true)}>
        Open settings
      </button>
      <SettingsDialog {...args} open={open} onOpenChange={setOpen} restoreFocusRef={opener} />
    </>
  );
}

const meta: Meta<typeof SettingsDialog> = {
  title: 'Settings/SettingsDialog',
  component: SettingsDialog,
  parameters: { layout: 'fullscreen', ...modalDocsParameters },
  args: { open: true, onOpenChange: () => {}, localeStorageProvider, themeStorageProvider },
  render: (args) => <SettingsHarness {...args} />,
};
export default meta;
type Story = StoryObj<typeof meta>;
export const LanguageAndThemes: Story = {
  play: async () => {
    const view = within(document.body);
    await expect(view.getByRole('dialog', { name: 'Settings' })).toBeInTheDocument();
    // The language radios only: the 24 themes sit behind the theme row's button.
    await expect(view.getAllByRole('radio')).toHaveLength(2);
    await expect(view.getByRole('region', { name: 'Color theme' })).toHaveTextContent('Light Blue');
    await userEvent.click(view.getByRole('button', { name: 'Change' }));
    // Settings closes and only Color theme stays open.
    await waitFor(() => expect(view.queryByRole('dialog', { name: 'Settings' })).toBeNull());
    const theme = await view.findByRole('dialog', { name: 'Color theme' });
    await expect(view.getAllByRole('dialog', { hidden: true })).toHaveLength(1);
    await expect(within(theme).getAllByRole('radio')).toHaveLength(24);
    await userEvent.click(within(theme).getByRole('radio', { name: /dark.*purple/i }));
    await expect(theme).toHaveTextContent('Dark Purple');
    // Saving closes Color theme and returns focus to the board opener without reopening Settings.
    await userEvent.click(within(theme).getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(view.queryAllByRole('dialog', { hidden: true })).toHaveLength(0));
    await waitFor(() => expect(view.getByRole('button', { name: 'Open settings' })).toHaveFocus());
    await userEvent.click(view.getByRole('button', { name: 'Open settings' }));
    await expect(await view.findByRole('region', { name: 'Color theme' })).toHaveTextContent(
      'Dark Purple',
    );
    await userEvent.click(await view.findByRole('radio', { name: '日本語' }));
  },
};
const failingStorage = (): Storage => ({
  ...memoryStorage(),
  setItem: () => {
    throw new Error('storage unavailable');
  },
});
export const StorageFailure: Story = {
  args: { localeStorageProvider: failingStorage, themeStorageProvider: failingStorage },
  play: async () => {
    const view = within(document.body);
    await userEvent.click(view.getByRole('button', { name: 'Change' }));
    const theme = await view.findByRole('dialog', { name: 'Color theme' });
    await userEvent.click(within(theme).getByRole('radio', { name: /dark.*purple/i }));
    await userEvent.click(within(theme).getByRole('button', { name: 'Save' }));
    // The failure shows in the dialog where the choice was made.
    await expect(within(theme).getByRole('alert')).toBeInTheDocument();
  },
};

/** The language choice on a phone sheet, in Japanese and dark. */
export const PhoneJapaneseDark: Story = {
  args: { kind: 'sheet' },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
  play: async () => {
    await expect(await within(document.body).findByRole('radio', { name: '日本語' })).toBeChecked();
  },
};
