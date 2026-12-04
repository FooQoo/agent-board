import { mainProject, resetBoard } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { setPreferences } from '../../helpers/preferences';
import {
  JA_COLORS,
  LOCALE_KEY,
  THEME_KEY,
  THEME_NAMES,
  expectTheme,
  html,
  openFresh,
  openSettings,
  openThemeDialog,
  saveTheme,
  storedTheme,
  synced,
} from '../../helpers/settings-ui';

// The color theme and the language chosen in Settings, and what the page does when the browser's storage is
// missing, wrong, or fails. The worker's serve is real; only the browser storage and a few failures are injected.
// The language and theme are reset to their defaults before every test (helpers/fixtures.ts).

let pageErrors: string[] = [];

test.beforeEach(async ({ page }) => {
  resetBoard(mainProject);
  pageErrors = [];
  page.on('pageerror', (error) => pageErrors.push(error.message));
});

test.afterEach(() => {
  expect(pageErrors).toEqual([]);
});

const lane = (page: Page, name: string) => page.getByRole('region', { name });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

/** Opens the board after `script` has run before the page (it prepares the storage boundary). */
async function openWith(page: Page, script: () => void): Promise<void> {
  await page.addInitScript(script);
  await page.goto('/');
  await expect(synced(page)).toHaveText(/^Synced/);
}

test('the theme dialog lists the 24 themes in order and previews a choice without keeping it until Save', async ({ page }) => {
  await openFresh(page);
  await expectTheme(page, 'Light', 'Blue');
  const dialog = await openSettings(page);
  // The settings dialog holds one row for the theme (its swatch and name) and the language radios only.
  await expect(dialog.getByRole('radio')).toHaveCount(2);
  await expect(dialog.getByRole('region', { name: 'Color theme' })).toContainText('Light Blue');
  await expect(dialog).toContainText('The language applies at once. Save to keep the color theme you preview.');
  const theme = await openThemeDialog(page);
  await expect(theme).toContainText('Light Blue');

  // Each row of Light and Dark lists the same 12 colors in the same order, named by mode and color.
  const group = theme.getByRole('radiogroup', { name: 'Color theme' });
  await expect(group.getByRole('radio')).toHaveCount(24);
  expect(await group.getByRole('radio').evaluateAll((items) => items.map((item) => item.getAttribute('aria-label')))).toEqual(
    THEME_NAMES.map(({ name }) => name),
  );
  // The checked radio has the focus when the dialog opens.
  await expect(theme.getByRole('radio', { name: 'Light Blue' })).toHaveAttribute('aria-checked', 'true');
  await expect(theme.getByRole('radio', { name: 'Light Blue' })).toBeFocused();

  // The page previews the choice while the browser keeps the saved value.
  const tile = theme.getByRole('radio', { name: 'Dark Teal', exact: true });
  await tile.click();
  await expect(tile).toHaveAttribute('aria-checked', 'true');
  await expect(group.getByRole('radio', { checked: true })).toHaveCount(1);
  await expect(tile).toBeFocused();
  await expect(theme).toContainText('Dark Teal');
  await expectTheme(page, 'Dark', 'Teal');
  expect(JSON.parse((await storedTheme(page))!)).toEqual({ mode: 'light', accent: 'blue' });

  // Save stores the preview and closes the dialog; focus returns to the menu button.
  await saveTheme(page);
  await expectTheme(page, 'Dark', 'Teal');
  expect(JSON.parse((await storedTheme(page))!)).toEqual({ mode: 'dark', accent: 'teal' });
  await expect(page.getByRole('button', { name: 'Menu', exact: true })).toBeFocused();
});

test('Cancel and Escape drop the preview, and a saved theme is kept after a reload', async ({ page }) => {
  await openFresh(page);
  await openSettings(page);
  let theme = await openThemeDialog(page);
  await theme.getByRole('radio', { name: 'Dark Pink', exact: true }).click();
  await expectTheme(page, 'Dark', 'Pink');
  await theme.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expectTheme(page, 'Light', 'Blue');

  await openSettings(page);
  theme = await openThemeDialog(page);
  await theme.getByRole('radio', { name: 'Dark Pink', exact: true }).click();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expectTheme(page, 'Light', 'Blue');

  await openSettings(page);
  theme = await openThemeDialog(page);
  await theme.getByRole('radio', { name: 'Dark Pink', exact: true }).click();
  await saveTheme(page);
  await expectTheme(page, 'Dark', 'Pink');
  await expect(lane(page, 'Todo')).toBeVisible();

  await page.reload();
  await expect(synced(page)).toHaveText(/^Synced/);
  await expectTheme(page, 'Dark', 'Pink');
  const reopened = await openSettings(page);
  await expect(reopened.getByRole('region', { name: 'Color theme' })).toContainText('Dark Pink');
  const reopenedTheme = await openThemeDialog(page);
  await expect(reopenedTheme.getByRole('radio', { name: 'Dark Pink', exact: true })).toHaveAttribute('aria-checked', 'true');
  await expect(reopenedTheme.getByRole('radio', { checked: true })).toHaveCount(1);
});

test('choosing the theme that is already in effect keeps it', async ({ page }) => {
  await openFresh(page);
  await openSettings(page);
  const theme = await openThemeDialog(page);
  await theme.getByRole('radio', { name: 'Light Blue' }).click();
  await expect(theme.getByRole('radio', { name: 'Light Blue' })).toHaveAttribute('aria-checked', 'true');
  await saveTheme(page);
  await expectTheme(page, 'Light', 'Blue');
  await page.reload();
  await expect(synced(page)).toHaveText(/^Synced/);
  await expectTheme(page, 'Light', 'Blue');
});

test('the language changes at once, keeps the dialog and the theme, and is saved', async ({ page }) => {
  await setPreferences({ theme: { mode: 'dark', accent: 'pink' } });
  await page.goto('/');
  await expect(synced(page)).toHaveText(/^Synced/);
  const dialog = await openSettings(page);
  await dialog.getByRole('radio', { name: '日本語' }).click();
  await expect(html(page)).toHaveAttribute('lang', 'ja');
  const japanese = page.getByRole('dialog', { name: '設定', exact: true });
  await expect(japanese).toBeVisible();
  await expect(japanese.getByRole('radio', { name: '日本語' })).toHaveAttribute('aria-checked', 'true');
  await expect(japanese.getByRole('region', { name: 'カラーテーマ' })).toContainText('ダーク・ピンク');
  await expect(japanese).toContainText('言語はすぐに切り替わります。カラーテーマは試してから保存できます。');
  expect(await page.evaluate((key) => localStorage.getItem(key), LOCALE_KEY)).toBe('ja');
  await expectTheme(page, 'Dark', 'Pink');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('button', { name: 'メニュー', exact: true })).toBeFocused();

  await page.reload();
  await expect(synced(page)).toHaveText(/^同期済み/);
  await expect(html(page)).toHaveAttribute('lang', 'ja');
  await expectTheme(page, 'Dark', 'Pink');
});

test('the Japanese names of all 24 themes follow the same order', async ({ page }) => {
  await openFresh(page);
  const dialog = await openSettings(page);
  await dialog.getByRole('radio', { name: '日本語' }).click();
  const themeJa = await openThemeDialog(page, true);
  const names = await themeJa
    .getByRole('radiogroup', { name: 'カラーテーマ' })
    .getByRole('radio')
    .evaluateAll((items) => items.map((item) => item.getAttribute('aria-label')));
  expect(names).toEqual(THEME_NAMES.map(({ mode, accent }) => `${mode === 'Light' ? 'ライト' : 'ダーク'}・${JA_COLORS[accent]}`));
  await themeJa.getByRole('radio', { name: 'ダーク・イエロー' }).click();
  await expect(themeJa).toContainText('ダーク・イエロー');
  await expectTheme(page, 'Dark', 'Yellow');
  await saveTheme(page, true);
  await expectTheme(page, 'Dark', 'Yellow');
});

test('a theme that cannot be saved shows the failure in the theme dialog', async ({ page }) => {
  await openFresh(page);
  await page.route('**/api/preferences', (route) =>
    route.request().method() === 'PUT' ? route.fulfill({ status: 500, body: 'no' }) : route.fallback(),
  );
  await openSettings(page);
  const theme = await openThemeDialog(page);
  await theme.getByRole('radio', { name: 'Dark Green' }).click();
  await theme.getByRole('button', { name: 'Save', exact: true }).click();
  // The alert is in the dialog where the choice was made, and only the theme dialog is open.
  await expect(theme.getByRole('alert')).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(1);
  await expectTheme(page, 'Dark', 'Green');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expectTheme(page, 'Light', 'Blue');
});

// ------------------------------------------------------------------ Initial theme and the storage

test.describe('the first theme in an OS dark browser', () => {
  test.use({ colorScheme: 'dark' });

  const unusable: [string, string | null][] = [
    ['nothing saved', null],
    ['text that is not JSON', '{oops'],
    ['a theme without an accent', '{"mode":"dark"}'],
    ['a theme with an unknown accent', '{"mode":"dark","accent":"magenta"}'],
    ['a theme with an unknown mode', '{"mode":"sepia","accent":"red"}'],
    ['a JSON array', '["dark","red"]'],
    ['a JSON null', 'null'],
  ];
  for (const [label, stored] of unusable) {
    test(`${label} opens Light Blue, not the OS setting`, async ({ page }) => {
      expect(await page.evaluate(() => matchMedia('(prefers-color-scheme: dark)').matches)).toBe(true);
      await page.addInitScript(
        ([key, value]) => {
          if (value !== null) localStorage.setItem(key as string, value as string);
        },
        [THEME_KEY, stored] as const,
      );
      await page.goto('/');
      await expect(synced(page)).toHaveText(/^Synced/);
      await expectTheme(page, 'Light', 'Blue');
      await expect(lane(page, 'Doing')).toBeVisible();
      await openSettings(page);
      const dialog = await openThemeDialog(page);
      const theme = dialog.getByRole('radiogroup', { name: 'Color theme' });
      await expect(theme.getByRole('radio', { checked: true })).toHaveCount(1);
      await expect(theme.getByRole('radio', { name: 'Light Blue' })).toHaveAttribute('aria-checked', 'true');
    });
  }

  test('a saved theme is used even though the OS is dark', async ({ page }) => {
    await setPreferences({ theme: { mode: 'light', accent: 'yellow' } });
    await page.goto('/');
    await expect(synced(page)).toHaveText(/^Synced/);
    await expectTheme(page, 'Light', 'Yellow');
  });
});

test.describe('the first theme in an OS light browser', () => {
  test.use({ colorScheme: 'light' });

  test('a saved dark theme is used', async ({ page }) => {
    await setPreferences({ theme: { mode: 'dark', accent: 'red' } });
    await page.goto('/');
    await expect(synced(page)).toHaveText(/^Synced/);
    await expectTheme(page, 'Dark', 'Red');
    await expect(html(page)).toHaveAttribute('lang', 'en');
  });
});

test.describe('a storage that fails', () => {
  test.use({ colorScheme: 'dark' });

  test('reading the saved theme throws: the page opens Light Blue and the board works', async ({ page }) => {
    await openWith(page, () => {
      const read = Storage.prototype.getItem;
      Storage.prototype.getItem = function (key: string) {
        if (key === 'agboard.theme') throw new DOMException('denied', 'SecurityError');
        return read.call(this, key);
      };
    });
    await expectTheme(page, 'Light', 'Blue');
    await expect(task(page, 12)).toBeVisible();
  });

  test('saving the browser copy throws: the choice still applies and the next page shows the saved choice', async ({ page }) => {
    await openWith(page, () => {
      const write = Storage.prototype.setItem;
      Storage.prototype.setItem = function (key: string, value: string) {
        if (key === 'agboard.theme') throw new DOMException('full', 'QuotaExceededError');
        return write.call(this, key, value);
      };
    });
    await openSettings(page);
    const theme = await openThemeDialog(page);
    await theme.getByRole('radio', { name: 'Dark Purple' }).click();
    await expect(theme.getByRole('radio', { name: 'Dark Purple' })).toHaveAttribute('aria-checked', 'true');
    await saveTheme(page);
    await expectTheme(page, 'Dark', 'Purple');
    expect(await storedTheme(page)).toBeNull();
    // The language is a different key and still saves.
    const dialog = await openSettings(page);
    await dialog.getByRole('radio', { name: '日本語' }).click();
    const japanese = page.getByRole('dialog', { name: '設定', exact: true });
    await expect(japanese).toBeVisible();
    await expect(japanese.getByRole('region', { name: 'カラーテーマ' })).toContainText('ダーク・パープル');
    expect(await page.evaluate((key) => localStorage.getItem(key), LOCALE_KEY)).toBe('ja');
    await page.keyboard.press('Escape');
    await expectTheme(page, 'Dark', 'Purple');

    await page.reload();
    await expect(synced(page)).toHaveText(/^同期済み/);
    // The server holds the choice, so a browser whose copy cannot be written still opens with it.
    await expectTheme(page, 'Dark', 'Purple');
  });

  test('the whole storage is unavailable: theme and language still apply while the page is open', async ({ page }) => {
    await openWith(page, () => {
      Object.defineProperty(window, 'localStorage', {
        get() {
          throw new DOMException('denied', 'SecurityError');
        },
      });
    });
    await expectTheme(page, 'Light', 'Blue');
    await openSettings(page);
    const theme = await openThemeDialog(page);
    await theme.getByRole('radio', { name: 'Dark Orange' }).click();
    await saveTheme(page);
    await expectTheme(page, 'Dark', 'Orange');
    const dialog = await openSettings(page);
    await dialog.getByRole('radio', { name: '日本語' }).click();
    await expect(html(page)).toHaveAttribute('lang', 'ja');
    const japanese = page.getByRole('dialog', { name: '設定', exact: true });
    await expect(japanese.getByRole('region', { name: 'カラーテーマ' })).toContainText('ダーク・オレンジ');
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expectTheme(page, 'Dark', 'Orange');
    await task(page, 12).click();
    await expect(page.getByRole('complementary', { name: 'タスクの詳細' }).getByRole('heading', { level: 2 })).toHaveText(
      'Restore a board from JSON',
    );
  });
});

// ------------------------------------------------------------------ Settings while loading or failing

test('the settings stay available while the board loads and when it cannot load', async ({ page }) => {
  let release!: () => void;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  let failing = false;
  await page.route('**/api/projects/*/summary', async (route) => {
    await gate;
    if (failing) await route.fulfill({ status: 500, body: 'boom' });
    else await route.fallback();
  });
  await page.goto('/', { waitUntil: 'commit' });
  await expect(page.getByRole('status', { name: 'Loading board…' })).toBeVisible();
  // While loading there is no board, so no Ask AI; the settings are there.
  await expect(page.getByRole('button', { name: 'Ask AI' })).toHaveCount(0);
  await openSettings(page);
  const loadingTheme = await openThemeDialog(page);
  await loadingTheme.getByRole('radio', { name: 'Dark Teal' }).click();
  await saveTheme(page);
  await expectTheme(page, 'Dark', 'Teal');
  await expect(page.getByRole('button', { name: 'Menu', exact: true })).toBeFocused();

  failing = true;
  release();
  await expect(page.getByRole('alert')).toContainText('Could not load this board.');
  await expect(page.getByRole('button', { name: 'Ask AI' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Retry' })).toBeVisible();
  await expect(page.getByRole('contentinfo')).toContainText('Not synced');
  // The theme chosen while loading is still in effect, and can be changed on the error screen.
  await expectTheme(page, 'Dark', 'Teal');
  await openSettings(page);
  const errorDialog = await openThemeDialog(page);
  await errorDialog.getByRole('radio', { name: 'Light Red' }).click();
  await expect(errorDialog).toBeVisible();
  await saveTheme(page);
  await expectTheme(page, 'Light', 'Red');

  failing = false;
  await page.getByRole('button', { name: 'Retry' }).click();
  await expect(task(page, 12)).toBeVisible();
  await expect(page.getByRole('button', { name: 'Ask AI' })).toBeVisible();
  await expectTheme(page, 'Light', 'Red');
});
