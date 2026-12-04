import { mainOrigin } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { getPreferences, setPreferences } from '../../helpers/preferences';
import { openHeaderItem, waitForSync } from '../../helpers/ui';

// The saved language and color theme belong to the serve and are shared by every screen. E-1 is the PC in two
// browsers, E-2 is the PC page and a phone-sized page open together, and E-3 is a phone that has never opened the
// board. The phone screen is the same page at a phone width, so every page here is on the worker's own serve. The
// language and theme are reset to their defaults before each test (helpers/fixtures.ts).

const html = (page: Page) => page.locator('html');
const phoneContext = { viewport: { width: 375, height: 812 }, hasTouch: true, locale: 'en-US', timezoneId: 'UTC' } as const;

/** `phone` opens the dialog with the settings button of the phone screen; the PC board has it in the header menu. */
async function choose(page: Page, dialogName: string, option: string, phone = false): Promise<void> {
  if (phone) await page.getByRole('button', { name: dialogName, exact: true }).click();
  else await openHeaderItem(page, dialogName);
  const dialog = page.getByRole('dialog', { name: dialogName });
  if (/^(Light|Dark|ライト|ダーク)/.test(option)) {
    // The themes are in their own dialog, which closes Settings on both PC and phone.
    // Save applies the choice, closes the theme dialog and returns to the board.
    await dialog.getByRole('button', { name: /^(Change|変更)$/ }).click();
    const theme = page.getByRole('dialog', { name: /^(Color theme|カラーテーマ)$/ });
    await expect(page.getByRole('dialog')).toHaveCount(1);
    await theme.getByRole('radio', { name: option, exact: true }).click();
    await theme.getByRole('button', { name: /^(Save|保存)$/ }).click();
  } else {
    await dialog.getByRole('radio', { name: option, exact: true }).click();
    await page.keyboard.press('Escape');
  }
  await expect(page.getByRole('dialog')).toHaveCount(0);
}

async function expectLook(page: Page, lang: string, mode: string, accent: string): Promise<void> {
  await expect(html(page)).toHaveAttribute('lang', lang);
  await expect(html(page)).toHaveAttribute('data-mode', mode);
  await expect(html(page)).toHaveAttribute('data-accent', accent);
}

test('E-1: a language and theme chosen in one PC browser open the same in a browser with empty storage', async ({ page: a, browser }) => {
  const contextB = await browser.newContext({ baseURL: `${mainOrigin()}/` });
  try {
    await a.goto('/');
    await waitForSync(a);
    await choose(a, 'Settings', 'Dark Teal');
    await choose(a, 'Settings', '日本語');
    await expectLook(a, 'ja', 'dark', 'teal');
    // The server holds the choice.
    await expect.poll(async () => getPreferences()).toMatchObject({ locale: 'ja', theme: { mode: 'dark', accent: 'teal' } });

    // Another browser: its storage has never held anything.
    const b = await contextB.newPage();
    await b.addInitScript(() => {
      (window as unknown as Record<string, number>).__storageAtStart = localStorage.length;
    });
    await b.goto('/');
    expect(await b.evaluate(() => (window as unknown as Record<string, number>).__storageAtStart)).toBe(0);
    await waitForSync(b);
    await expectLook(b, 'ja', 'dark', 'teal');
    await expect(b.getByRole('button', { name: 'メニュー', exact: true })).toBeVisible();
  } finally {
    await contextB.close();
  }
});

test('E-2: a change on the phone reaches the PC page, and a change on the PC reaches the phone, without a reload', async ({ browser, page: pc }) => {
  const context = await browser.newContext({ ...phoneContext, baseURL: `${mainOrigin()}/` });
  try {
    await pc.goto('/');
    await waitForSync(pc);
    await expectLook(pc, 'en', 'light', 'blue');
    const phone = await context.newPage();
    await phone.goto('/');
    await expect(phone.getByRole('button', { name: 'Settings', exact: true })).toBeVisible();
    await expectLook(phone, 'en', 'light', 'blue');

    // Neither page may reload: a marker on each window must survive.
    await pc.evaluate(() => {
      (window as unknown as Record<string, number>).__kept = 1;
    });
    await phone.evaluate(() => {
      (window as unknown as Record<string, number>).__kept = 1;
    });

    // Phone to PC: the language, then the theme. A theme that is only previewed on the phone stays there.
    await choose(phone, 'Settings', '日本語', true);
    await expect(html(phone)).toHaveAttribute('lang', 'ja');
    await expect(html(pc)).toHaveAttribute('lang', 'ja');
    await phone.getByRole('button', { name: '設定', exact: true }).click();
    await phone.getByRole('dialog', { name: '設定' }).getByRole('button', { name: '変更' }).click();
    const picker = phone.getByRole('dialog', { name: 'カラーテーマ' });
    await picker.getByRole('radio', { name: 'ダーク・オレンジ' }).click();
    await expectLook(phone, 'ja', 'dark', 'orange');
    await expectLook(pc, 'ja', 'light', 'blue');
    await picker.getByRole('button', { name: 'キャンセル' }).click();
    await expectLook(phone, 'ja', 'light', 'blue');
    await choose(phone, '設定', 'ダーク・オレンジ', true);
    await expectLook(pc, 'ja', 'dark', 'orange');
    expect(await getPreferences()).toMatchObject({ locale: 'ja', theme: { mode: 'dark', accent: 'orange' } });

    // PC to phone: the language, then the theme.
    await choose(pc, '設定', 'English');
    await expect(html(pc)).toHaveAttribute('lang', 'en');
    await expect(html(phone)).toHaveAttribute('lang', 'en');
    await choose(pc, 'Settings', 'Light Pink');
    await expectLook(phone, 'en', 'light', 'pink');
    await expectLook(pc, 'en', 'light', 'pink');

    expect(await pc.evaluate(() => (window as unknown as Record<string, number>).__kept)).toBe(1);
    expect(await phone.evaluate(() => (window as unknown as Record<string, number>).__kept)).toBe(1);
  } finally {
    await context.close();
  }
});

test('E-3: a phone with empty storage opens the board in the language and theme saved on the PC', async ({ browser }) => {
  await setPreferences({ locale: 'ja', theme: { mode: 'dark', accent: 'teal' } });
  const context = await browser.newContext({ ...phoneContext, baseURL: `${mainOrigin()}/` });
  try {
    const phone = await context.newPage();
    await phone.goto('/');
    await expect(phone.getByRole('button', { name: '設定', exact: true })).toBeVisible();
    await expectLook(phone, 'ja', 'dark', 'teal');
  } finally {
    await context.close();
  }
});
