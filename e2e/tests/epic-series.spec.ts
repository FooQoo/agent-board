// The series control of an epic: one press runs the epic's Todo cards in wave order with no confirmation. Here the
// cards have no agent with a tool, so the press stops the series at once with a visible reason; the runs themselves
// are covered by the Rust suite with a stand-in provider.

import { expect, test, type Page } from '../helpers/fixtures';
import { agpjOk, mainProject, projectId, resetBoard } from '../helpers/agpj';
import { readBoardAfterReset, waitForSync } from '../helpers/ui';

// The series is stored beside the board, which a board reset does not clear, so each test uses an epic of its own.
const epicOf = () => (test.info().title.includes('phone') ? 'PHONESERIES' : 'SERIES');

test.beforeEach(() => {
  resetBoard(mainProject);
  const epic = epicOf();
  agpjOk(mainProject, ['epic', 'add', epic, '--name', 'Series epic', '--color', '#7C3AED', '--actor', 'human']);
  agpjOk(mainProject, ['add', 'First step', '--assignee', 'ai', '--actor', 'human', '--epic', epic]);
  agpjOk(mainProject, ['add', 'Second step', '--assignee', 'ai', '--actor', 'human', '--epic', epic]);
});

async function openEpic(page: Page) {
  await page.goto(`/?project=${projectId(mainProject)}`);
  await waitForSync(page);
  await readBoardAfterReset(page);
  await page.locator(`[data-epic-label="${epicOf()}"]`).first().click();
  const dialog = page.getByRole('dialog').filter({ has: page.getByRole('textbox', { name: 'Title' }) });
  await expect(dialog).toBeVisible();
  return dialog;
}

async function pressAndRead(page: Page) {
  const dialog = await openEpic(page);
  const control = dialog.locator('.epic-series');
  await expect(control).toBeVisible();
  await expect(control.getByRole('status')).toHaveCount(0);
  // One press, no confirmation dialog.
  await control.getByRole('button', { name: 'Run in order' }).click();
  await expect(control.getByRole('status')).toContainText('has no agent with a tool');
  await expect(page.getByRole('dialog')).toHaveCount(1);
  await expect(control.getByRole('button', { name: 'Continue in order' })).toBeEnabled();
  return control;
}

test('one press starts the series and a card without a tool stops it with the reason shown', async ({ page }) => {
  const control = await pressAndRead(page);
  await expect(control).toHaveAttribute('data-series-state', 'stopped');
});

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  test("the control and its reason fit the phone drawer's Epic tab", async ({ page }) => {
    await page.goto(`/?project=${projectId(mainProject)}`);
    await page.getByRole('tab', { name: /^Todo/ }).click();
    await page
      .getByRole('tabpanel', { name: /^Todo/ })
      .getByRole('article', { name: /First step/ })
      .getByRole('button', { name: 'First step' })
      .click();
    await page.getByRole('tab', { name: 'Epic', exact: true }).click();
    const control = page.locator('.epic-series');
    await expect(control).toBeVisible();
    await control.getByRole('button', { name: 'Run in order' }).click();
    await expect(control.getByRole('status')).toContainText('has no agent with a tool');
    const box = (await control.boundingBox())!;
    expect(box.x + box.width).toBeLessThanOrEqual(390);
  });
});
