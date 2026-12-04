import { expect, type Locator, type Page } from '@playwright/test';
import { openHeaderItem, waitForSync } from './ui';

// The settings dialog and the color theme dialog, as the settings specs use them.

export const ACCENTS = ['Blue', 'Sky', 'Cyan', 'Teal', 'Green', 'Lime', 'Yellow', 'Orange', 'Red', 'Pink', 'Purple', 'Gray'] as const;
export type Accent = (typeof ACCENTS)[number];
export type Mode = 'Light' | 'Dark';

/** Every theme in the order the dialog lists them: each mode, the 12 colors in turn. */
export const THEME_NAMES = (['Light', 'Dark'] as const).flatMap((mode) =>
  ACCENTS.map((accent) => ({ mode, accent, name: `${mode} ${accent}` })),
);

export const JA_COLORS: Record<Accent, string> = {
  Blue: 'ブルー',
  Sky: 'スカイ',
  Cyan: 'シアン',
  Teal: 'ティール',
  Green: 'グリーン',
  Lime: 'ライム',
  Yellow: 'イエロー',
  Orange: 'オレンジ',
  Red: 'レッド',
  Pink: 'ピンク',
  Purple: 'パープル',
  Gray: 'グレー',
};

export const THEME_KEY = 'agboard.theme';
export const LOCALE_KEY = 'agboard.locale';

/** The page background of each mode: the one color check that tells a light screen from a dark one. */
const PAGE_BG: Record<Mode, string> = { Light: 'rgb(246, 247, 249)', Dark: 'rgb(15, 19, 24)' };

export const html = (page: Page): Locator => page.locator('html');
export const synced = (page: Page): Locator => page.getByRole('contentinfo').getByRole('status');

/** Opens the board with the storage this test starts with (a new browser context: empty). */
export async function openFresh(page: Page): Promise<void> {
  await page.goto('/');
  await waitForSync(page);
  // The browser starts empty; its copy then follows what the server saved (the defaults at the start of a test).
  await expect
    .poll(() => page.evaluate((keys) => keys.map((key) => localStorage.getItem(key)), [THEME_KEY, LOCALE_KEY]))
    .toEqual(['{"mode":"light","accent":"blue"}', 'en']);
}

export async function openSettings(page: Page, name = 'Settings'): Promise<Locator> {
  await openHeaderItem(page, name);
  const dialog = page.getByRole('dialog', { name });
  await expect(dialog).toBeVisible();
  return dialog;
}

/** Opens the color theme dialog from the settings dialog (closing settings) and returns it. */
export async function openThemeDialog(page: Page, ja = false): Promise<Locator> {
  const settings = page.getByRole('dialog', { name: ja ? '設定' : 'Settings', exact: true });
  await settings.getByRole('button', { name: ja ? '変更' : 'Change', exact: true }).click();
  const theme = page.getByRole('dialog', { name: ja ? 'カラーテーマ' : 'Color theme', exact: true });
  await expect(theme).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(1);
  return theme;
}

/** Saves the choice made in the theme dialog; the dialog closes without reopening settings. */
export async function saveTheme(page: Page, ja = false): Promise<void> {
  await page
    .getByRole('dialog', { name: ja ? 'カラーテーマ' : 'Color theme', exact: true })
    .getByRole('button', { name: ja ? '保存' : 'Save', exact: true })
    .click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
}

/** What the page shows of a theme: the root's attributes, its color scheme, and the page background. */
export async function expectTheme(page: Page, mode: Mode, accent: Accent): Promise<void> {
  const root = html(page);
  await expect(root).toHaveAttribute('data-mode', mode.toLowerCase());
  await expect(root).toHaveAttribute('data-accent', accent.toLowerCase());
  await expect(root).toHaveClass(mode === 'Dark' ? /(^|\s)dark(\s|$)/ : /^(?!.*\bdark\b).*$/);
  await expect(root).toHaveCSS('color-scheme', mode.toLowerCase());
  await expect(page.locator('body')).toHaveCSS('background-color', PAGE_BG[mode]);
}

export const storedTheme = (page: Page): Promise<string | null> => page.evaluate((key) => localStorage.getItem(key), THEME_KEY);
