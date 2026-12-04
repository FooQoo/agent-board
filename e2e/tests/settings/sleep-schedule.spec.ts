import { cliOk, createEmptyProject, projectId } from '../../helpers/cli';
import { expect, fixedInstant, pinClock, test, type Locator, type Page } from '../../helpers/own-serve';
import { openHeaderItem } from '../../helpers/ui';

// The sleep schedule in Settings and in the header, on the PC and the phone. The browser's clock is fixed to
// `fixedInstant` (09:41 UTC). The serve and the CLI read the machine's own clock, which no spec can set, so the
// schedule is one window that covers the whole day, 00:00 to 23:59 (UTC, as the serve and the CLI run with TZ=UTC): the
// board is inside it at every minute but the last one of the day, and nothing depends on when the test runs.
// Every test has a data area and a serve of its own, so no mode is left over from another test.
test.use({ fixedTime: fixedInstant });

const PROJECT = 'Sleep Board';
const START = '00:00';
const END = '23:59';

test.beforeEach(({ ownServe }) => {
  createEmptyProject(ownServe.home, PROJECT);
});

const cli = (ownServe: { home: string }, ...args: string[]) => cliOk(PROJECT, args, ownServe.home);
const readMode = (ownServe: { home: string }) => JSON.parse(cli(ownServe, 'mode', '--json').stdout);
const boardPath = (ownServe: { home: string }) => `/?project=${projectId(PROJECT, ownServe.home)}`;
const chip = (page: Page) => page.getByRole('status', { name: /^Sleep mode:/ });

async function openSettings(page: Page, phone = false) {
  if (phone) await page.getByRole('button', { name: 'Settings', exact: true }).click();
  else await openHeaderItem(page, 'Settings');
  const dialog = page.getByRole('dialog', { name: 'Settings' });
  await expect(dialog).toBeVisible();
  return dialog;
}

/** Sets a time in a PC time field: type it and press Enter. */
async function typeTime(settings: Locator, label: string, time: string) {
  const field = settings.getByRole('textbox', { name: label });
  await field.fill(time);
  await field.press('Enter');
  await expect(field).not.toHaveAttribute('aria-invalid');
  await expect(field).toHaveValue(time);
}

test('a sleep schedule saved on the PC updates both headers and can be turned off on the phone', async ({ page, browser, ownServe }) => {
  // The schedule has times to show but is off, as it is after a person set it and turned it off.
  cli(ownServe, 'mode', 'schedule', '--start', '01:00', '--end', '02:00');
  cli(ownServe, 'mode', 'schedule', '--off');
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, baseURL: ownServe.url });
  try {
    await pinClock(phone);
    const phonePage = await phone.newPage();
    await Promise.all([page.goto(boardPath(ownServe)), phonePage.goto(boardPath(ownServe))]);
    const settings = await openSettings(page);
    await typeTime(settings, 'From', START);
    await expect.poll(() => readMode(ownServe).schedule.start).toBe(START);
    await typeTime(settings, 'Until', END);
    await expect.poll(() => readMode(ownServe).schedule.end).toBe(END);
    const enabled = settings.getByRole('checkbox', { name: 'Sleep on a schedule' });
    await enabled.click();
    await expect(enabled).toBeChecked();
    await page.keyboard.press('Escape');
    await expect(chip(page)).toContainText('Sleep');
    await expect(chip(page).getByText(/^until /)).toBeVisible();
    await expect(chip(phonePage)).toContainText('Sleep', { timeout: 15_000 });
    expect(cli(ownServe, 'mode').stdout).toContain('by the schedule');

    const phoneSettings = await openSettings(phonePage, true);
    await expect(phoneSettings.getByLabel('From')).toHaveValue(START);
    await expect(phoneSettings.getByLabel('Until')).toHaveValue(END);
    const phoneEnabled = phoneSettings.getByRole('checkbox', { name: 'Sleep on a schedule' });
    await phoneEnabled.tap();
    await expect(phoneEnabled).not.toBeChecked();
    await phonePage.keyboard.press('Escape');
    await expect(chip(phonePage)).toHaveCount(0);
    await expect(chip(page)).toHaveCount(0, { timeout: 15_000 });
    await expect(page.getByRole('img', { name: /^Sleep mode is off/ })).toHaveAttribute('aria-disabled', 'true');
  } finally {
    await phone.close();
  }
});

test('a CLI override changes the open board, and settings can return control to the schedule', async ({ page, ownServe }) => {
  cli(ownServe, 'mode', 'schedule', '--start', START, '--end', END);
  await page.goto(boardPath(ownServe));
  await expect(chip(page)).toContainText('Sleep');

  cli(ownServe, 'mode', 'sparring');
  await expect(chip(page)).toHaveCount(0, { timeout: 15_000 });
  const dialog = await openSettings(page);
  await dialog.getByRole('button', { name: 'Follow the schedule' }).click();
  await page.keyboard.press('Escape');
  await expect(chip(page)).toContainText('Sleep');
  expect(cli(ownServe, 'mode').stdout).toContain('by the schedule');
});

test('settings can end manual sleep without enabling a schedule', async ({ page, ownServe }) => {
  cli(ownServe, 'mode', 'sleep');
  await page.goto(boardPath(ownServe));
  await expect(chip(page)).toContainText('Sleep');

  const dialog = await openSettings(page);
  await expect(dialog.getByRole('checkbox', { name: 'Sleep on a schedule' })).not.toBeChecked();
  await dialog.getByRole('button', { name: 'End sleep', exact: true }).click();
  await page.keyboard.press('Escape');
  await expect(chip(page)).toHaveCount(0);
});
