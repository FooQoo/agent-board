import type { Page } from '@playwright/test';
import { expect, noteField, openCard, runLog, runNow, test } from '../../helpers/agent-run';
import { resetPreferences } from '../../helpers/preferences';
import { openHeaderItem } from '../../helpers/ui';

// The single-modal and single-drawer rule on a PC window, a phone, and a narrow tablet: opening a replacement
// modal or drawer closes the previous one (a live run log included), closing it returns directly to the board
// without reopening the previous screen, unsaved input is protected, and a running agent keeps working when its log
// is closed so the log can be reopened later. The live run is the shared fake `claude` on the script `switching`
// (docs/dev/concepts/fake-agents.md): it announces itself, reads a file, and waits for a note. Every test adds the
// card it runs.

const READY = 'Live switching session ready.';

// The color theme the phone test saves is kept by the serve of this worker, so the next test starts from the default.
test.afterEach(async ({ runBoard }) => {
  await resetPreferences(runBoard.url.replace(/\/$/, ''));
});

test.describe('on a PC window', () => {
  test.beforeEach(async ({ page, runBoard }) => {
    await page.goto(runBoard.boardUrl());
  });

  test('Settings hands over to Color theme, Notifications, and Agents, and never reopens when they close', async ({ page }) => {
    const menu = page.getByRole('button', { name: 'Menu', exact: true });
    await openHeaderItem(page, 'Settings');
    await expect(page.getByRole('dialog', { name: 'Settings', exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Change', exact: true }).click();
    await expect(page.getByRole('dialog')).toHaveCount(1);
    await expect(page.getByRole('dialog', { name: 'Color theme', exact: true })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(menu).toBeFocused();

    await openHeaderItem(page, 'Settings');
    await page.getByRole('button', { name: 'Notification settings' }).click();
    await expect(page.getByRole('dialog')).toHaveCount(1);
    await expect(page.getByRole('dialog', { name: 'Notifications', exact: true })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(menu).toBeFocused();

    await openHeaderItem(page, 'Settings');
    await page.getByRole('region', { name: 'Agents', exact: true }).getByRole('button', { name: 'Manage' }).click();
    await expect(page.getByRole('dialog')).toHaveCount(1);
    await expect(page.getByRole('dialog', { name: 'Agents', exact: true })).toBeVisible();
    await expect.poll(() => page.evaluate(() => !!document.activeElement?.closest('[role="dialog"]'))).toBe(true);
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(menu).toBeFocused();
  });

  test('a dirty Ask AI opens the discard question alone, keeps its input on Keep editing, and closes on Discard', async ({ page }) => {
    const askButton = page.getByRole('button', { name: 'Ask AI', exact: true });
    await askButton.click();
    const ask = page.getByRole('dialog', { name: 'Ask AI', exact: true });
    await expect(ask).toBeVisible();
    await ask.getByRole('textbox').fill('Unsaved PC request');
    await page.keyboard.press('Escape');
    const confirm = page.getByRole('dialog', { name: 'Discard changes?', exact: true });
    await expect(confirm).toBeVisible();
    await expect(page.getByRole('dialog')).toHaveCount(1);
    await confirm.getByRole('button', { name: 'Keep editing', exact: true }).click();
    await expect(ask).toBeVisible();
    await expect(ask.getByRole('textbox')).toHaveValue('Unsaved PC request');
    await page.keyboard.press('Escape');
    await expect(confirm).toBeVisible();
    await confirm.getByRole('button', { name: 'Discard and close', exact: true }).click();
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(askButton).toBeFocused();
  });

  test('closing a live run log leaves the agent running, and the log opens again', async ({ page, runBoard }) => {
    runBoard.fake.useScript('switching');
    const title = 'PC switching task';
    runBoard.addCard(title);
    await openCard(page, new RegExp(title));
    // The card never ran: Run now starts it and opens its log, which is the only dialog.
    await page.getByRole('button', { name: 'Run now' }).click();
    const log = runLog(page);
    await expect(log).toBeVisible();
    await expect(page.getByRole('dialog')).toHaveCount(1);
    await expect(log.getByText(READY)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);

    // Focus returns to an operable board control, and the log of the same live run opens again with its field.
    await expect.poll(() => page.evaluate(() => document.activeElement?.tagName)).toBe('BUTTON');
    await openCard(page, new RegExp(title), 'Doing');
    await page.getByRole('button', { name: 'Execution log' }).click();
    await expect(log).toBeVisible();
    await expect(log.getByText(READY)).toBeVisible();
    await expect(noteField(log)).toBeVisible();
    await log.getByRole('button', { name: 'Stop the run' }).click();
    await expect(page.getByRole('dialog')).toHaveCount(0);
  });
});

async function navTap(page: Page, name: string | RegExp): Promise<void> {
  // The open sheet marks the page behind it aria-hidden, which hides the bar from role queries, so the bar is found
  // by its attribute and the button by its label.
  await page.locator('[data-phone-nav-bar] button', { hasText: name }).click();
}

for (const [label, viewport] of [
  ['phone', { width: 390, height: 844 }],
  ['narrow tablet', { width: 767, height: 1024 }],
] as const) {
  test.describe(`on a ${label}`, () => {
    test.use({ viewport });

    test('drawers switch cleanly from a live run log and protect unsaved input', async ({ page, runBoard }) => {
      runBoard.fake.useScript('switching');
      const title = `Switching drawers ${label}`;
      runBoard.addCard(title);
      const log = await runNow(page, runBoard, title, { greeting: false });
      await expect(page.getByRole('dialog')).toHaveCount(1);
      await expect(log.getByText(READY)).toBeVisible();

      // Switch from the live run log sheet to Messages via the bottom navigation bar.
      await navTap(page, /^Messages/);
      await expect(page.getByRole('dialog', { name: 'Messages' })).toBeVisible();
      await expect(page.getByRole('dialog')).toHaveCount(1);

      // Switch to Ask AI, type unsaved text, tap Settings: the discard question protects the text.
      await navTap(page, /^Ask/);
      const ask = page.getByRole('dialog', { name: 'Ask AI' });
      await expect(ask).toBeVisible();
      await expect(page.getByRole('dialog')).toHaveCount(1);
      await ask.getByRole('textbox').fill('Unsaved phone request');

      await navTap(page, 'Settings');
      const confirm = page.getByRole('dialog', { name: 'Discard changes?' });
      await expect(confirm).toBeVisible();
      await expect(page.getByRole('dialog')).toHaveCount(1);
      await confirm.getByRole('button', { name: 'Keep editing' }).click();
      await expect(ask).toBeVisible();
      await expect(ask.getByRole('textbox')).toHaveValue('Unsaved phone request');

      await navTap(page, 'Settings');
      await expect(confirm).toBeVisible();
      await confirm.getByRole('button', { name: 'Discard and close' }).click();
      const settings = page.getByRole('dialog', { name: 'Settings' });
      await expect(settings).toBeVisible();
      await expect(page.getByRole('dialog')).toHaveCount(1);

      // Open Color theme from Settings (it replaces Settings), choose a theme, and save: back on the board directly.
      await settings.getByRole('button', { name: 'Change', exact: true }).click();
      const theme = page.getByRole('dialog', { name: 'Color theme' });
      await expect(theme).toBeVisible();
      await expect(page.getByRole('dialog')).toHaveCount(1);
      await theme.getByRole('radio', { name: 'Dark Blue', exact: true }).click();
      await theme.getByRole('button', { name: 'Save', exact: true }).click();
      await expect(page.getByRole('dialog')).toHaveCount(0);
    });

    test('a live run log closed by another drawer leaves the agent running, and the log opens again', async ({ page, runBoard }) => {
      runBoard.fake.useScript('switching');
      const title = `Reopen the log ${label}`;
      runBoard.addCard(title);
      const log = await runNow(page, runBoard, title, { greeting: false });
      await expect(log.getByText(READY)).toBeVisible();

      // The bar's Board item closes the log and goes straight to the board.
      await navTap(page, /^Board/);
      await expect(page.getByRole('dialog')).toHaveCount(0);

      // The card's drawer and its log open again: the run kept going.
      await openCard(page, new RegExp(title), 'Doing');
      await page.getByRole('dialog').getByRole('button', { name: 'Execution log' }).click();
      await expect(log).toBeVisible();
      await expect(log.getByText(READY)).toBeVisible();
      await expect(noteField(log)).toBeVisible();
    });
  });
}
