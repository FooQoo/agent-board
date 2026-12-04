import { expect, pinClock, test, type Locator, type Page } from '../helpers/fixtures';
import { cliOk, mainProject, mainUrl, resetBoard } from '../helpers/cli';
import { resetPreferences } from '../helpers/preferences';
import { openHeaderItem } from '../helpers/ui';

// The serve and the CLI evaluate the schedule on the machine's own clock, which no spec can set, so the window
// cannot be tied to a time the spec chooses. Instead the spec reads the clock once per test, writes every window
// as an offset from that one instant, and fixes the browser to the same instant. A window reaches at least 2 hours
// to either side of it (see `clock`), so the minutes a test takes cannot carry the machine's clock out of the
// window, and a window across midnight is evaluated by the same rule as any other.
let anchor = new Date();

test.beforeEach(async ({ context }) => {
  anchor = new Date();
  await pinClock(context, anchor);
  resetBoard(mainProject);
  await resetPreferences();
  cliOk(mainProject, ['mode', 'schedule', '--start', clock(-4), '--end', clock(4)]);
  cliOk(mainProject, ['mode', 'schedule', '--off']);
  cliOk(mainProject, ['mode', 'auto']);
});

test.afterEach(() => {
  cliOk(mainProject, ['mode', 'schedule', '--off']);
  cliOk(mainProject, ['mode', 'auto']);
});

const readMode = () => JSON.parse(cliOk(mainProject, ['mode', '--json']).stdout);
const chip = (page: Page) => page.getByRole('status', { name: /^Sleep mode:/ });

async function openSettings(page: Page, phone = false) {
  if (phone) await page.getByRole('button', { name: 'Settings', exact: true }).click();
  else await openHeaderItem(page, 'Settings');
  const dialog = page.getByRole('dialog', { name: 'Settings' });
  await expect(dialog).toBeVisible();
  return dialog;
}

/** Sets a time with the PC picker: open it, pick the hour and the minute, and press Set. */
async function pickTime(page: Page, settings: Locator, label: string, time: string) {
  const [hour, minute] = time.split(':');
  await settings.getByRole('button', { name: new RegExp(`^${label}:`) }).click();
  const picker = page.getByRole('dialog', { name: label });
  const option = (column: string, name: string | undefined) =>
    picker.getByRole('listbox', { name: column }).getByRole('option', { name, exact: true });
  await option('Hour', hour).click();
  await option('Minute', minute).click();
  await picker.getByRole('button', { name: 'Set' }).click();
  await expect(picker).toHaveCount(0);
  await expect(settings.getByRole('button', { name: `${label}: ${time}` })).toBeVisible();
}

// The e2e servers and commands run with TZ=UTC, so the window is written in UTC, as an offset from `anchor`.
function clock(offsetHours: number) {
  const time = new Date(anchor.getTime() + offsetHours * 3_600_000);
  return `${String(time.getUTCHours()).padStart(2, '0')}:${String(time.getUTCMinutes()).padStart(2, '0')}`;
}

test('a sleep schedule saved on the PC updates both headers and can be turned off on the phone', async ({
  page,
  browser,
}) => {
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true });
  try {
    await pinClock(phone, anchor);
    const phonePage = await phone.newPage();
    await Promise.all([page.goto(mainUrl()), phonePage.goto(mainUrl())]);
    const settings = await openSettings(page);
    const start = clock(-2);
    const end = clock(2);
    await pickTime(page, settings, 'From', start);
    await expect.poll(() => readMode().schedule.start).toBe(start);
    await pickTime(page, settings, 'Until', end);
    await expect.poll(() => readMode().schedule.end).toBe(end);
    const enabled = settings.getByRole('checkbox', { name: 'Sleep on a schedule' });
    await enabled.click();
    await expect(enabled).toBeChecked();
    await page.keyboard.press('Escape');
    await expect(chip(page)).toContainText('Sleep');
    await expect(chip(page).getByText(/^until /)).toBeVisible();
    await expect(chip(phonePage)).toContainText('Sleep', { timeout: 15_000 });
    expect(cliOk(mainProject, ['mode']).stdout).toContain('by the schedule');

    const phoneSettings = await openSettings(phonePage, true);
    await expect(phoneSettings.getByLabel('From')).toHaveValue(start);
    await expect(phoneSettings.getByLabel('Until')).toHaveValue(end);
    const phoneEnabled = phoneSettings.getByRole('checkbox', { name: 'Sleep on a schedule' });
    await phoneEnabled.tap();
    await expect(phoneEnabled).not.toBeChecked();
    await phonePage.keyboard.press('Escape');
    await expect(chip(phonePage)).toHaveCount(0);
    await expect(chip(page)).toHaveCount(0, { timeout: 15_000 });
    await expect(page.getByRole('img', { name: /^Sleep mode is off/ })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
  } finally {
    await phone.close();
  }
});

test('a CLI override changes the open board, and settings can return control to the schedule', async ({
  page,
}) => {
  cliOk(mainProject, ['mode', 'schedule', '--start', clock(-2), '--end', clock(2)]);
  await page.goto(mainUrl());
  await expect(chip(page)).toContainText('Sleep');

  cliOk(mainProject, ['mode', 'sparring']);
  await expect(chip(page)).toHaveCount(0, { timeout: 15_000 });
  const dialog = await openSettings(page);
  await dialog.getByRole('button', { name: 'Follow the schedule' }).click();
  await page.keyboard.press('Escape');
  await expect(chip(page)).toContainText('Sleep');
  expect(cliOk(mainProject, ['mode']).stdout).toContain('by the schedule');
});

test('settings can end manual sleep without enabling a schedule', async ({ page }) => {
  cliOk(mainProject, ['mode', 'sleep']);
  await page.goto(mainUrl());
  await expect(chip(page)).toContainText('Sleep');

  const dialog = await openSettings(page);
  await expect(dialog.getByRole('checkbox', { name: 'Sleep on a schedule' })).not.toBeChecked();
  await dialog.getByRole('button', { name: 'End sleep', exact: true }).click();
  await page.keyboard.press('Escape');
  await expect(chip(page)).toHaveCount(0);
});
