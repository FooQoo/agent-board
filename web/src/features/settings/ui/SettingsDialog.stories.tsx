import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, userEvent, within } from 'storybook/test';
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
const meta: Meta<typeof SettingsDialog> = {
  title: 'Settings/SettingsDialog',
  component: SettingsDialog,
  parameters: { layout: 'fullscreen', ...modalDocsParameters },
  args: { open: true, onOpenChange: () => {}, localeStorageProvider, themeStorageProvider },
};
export default meta;
type Story = StoryObj<typeof meta>;
export const LanguageAndThemes: Story = {
  play: async () => {
    const view = within(document.body);
    await expect(view.getByRole('dialog')).toBeInTheDocument();
    // The language radios only: the 24 themes sit behind the theme row's button.
    await expect(view.getAllByRole('radio')).toHaveLength(2);
    await expect(view.getByRole('region', { name: 'Color theme' })).toHaveTextContent('Light Blue');
    await userEvent.click(view.getByRole('button', { name: 'Change' }));
    const theme = await view.findByRole('dialog', { name: 'Color theme' });
    await expect(within(theme).getAllByRole('radio')).toHaveLength(24);
    await userEvent.click(within(theme).getByRole('radio', { name: /dark.*purple/i }));
    await expect(view.getByRole('region', { hidden: true, name: 'Color theme' })).toHaveTextContent(
      'Dark Purple',
    );
    await userEvent.keyboard('{Escape}');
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
    // The failure shows in the dialog where the choice was made.
    await expect(within(theme).getByRole('alert')).toBeInTheDocument();
  },
};
