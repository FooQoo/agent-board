import { phoneBar } from '../../helpers/board-ui';
import { expect, laneTab, test } from '../../helpers/phone';
import { settledBox } from '../../helpers/ui';

// The phone screen's bottom bar and the sheets it opens. Each test has a data area and a serve of its own.
test.use({ viewport: { width: 375, height: 812 }, hasTouch: true });

test('the bottom bar has Board, Lamp, Archive and Settings, and the entry points it took over are gone', async ({ page, phone }) => {
  await phone.seed([{ title: 'Bar todo', lane: 'todo' }]);
  await phone.open(page);
  const bar = phoneBar(page);
  await expect(bar).toBeVisible();
  await expect(bar.getByRole('button')).toHaveText(['Board', 'Lamp', 'Archive', 'Settings']);
  await expect(bar.getByRole('button', { name: 'Board' })).toHaveAttribute('aria-current', 'page');
  // The strip, the header and the lanes keep no entry of their own.
  await expect(page.getByRole('button', { name: 'Refresh' })).toHaveCount(0);
});

test('Lamp shows the Lamp screen in place of the lanes, and Board brings the lanes back', async ({ page, phone }) => {
  await phone.seed([{ title: 'Bar todo', lane: 'todo' }]);
  await phone.open(page);
  const bar = phoneBar(page);
  await bar.getByRole('button', { name: 'Lamp' }).tap();
  await expect(page.getByRole('region', { name: 'Lamp' })).toBeVisible();
  await expect(page.getByRole('tablist', { name: 'Lanes' })).toHaveCount(0);
  await expect(bar.getByRole('button', { name: 'Lamp' })).toHaveAttribute('aria-current', 'page');

  await bar.getByRole('button', { name: 'Board' }).tap();
  await expect(page.getByRole('tablist', { name: 'Lanes' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Lamp' })).toHaveCount(0);
});

test('the bottom bar stays in front of an open sheet, and its items switch sheets', async ({ page, phone }) => {
  await phone.seed([{ title: 'Bar todo', lane: 'todo' }]);
  await phone.open(page);
  // The dialog marks the page behind it aria-hidden, so the bar, which stays in front of the sheet, is found by its
  // class while a sheet is open.
  const bar = page.locator('.phone-nav');
  const item = (name: string) => bar.locator('button', { hasText: name });
  await phoneBar(page).getByRole('button', { name: 'Archived tasks' }).tap();
  const archived = page.getByRole('dialog', { name: 'Archived tasks' });
  await expect(archived).toBeVisible();
  await settledBox(archived);

  // What a finger lands on in the middle of the bar is the bar, not the sheet or its backdrop.
  const barBox = await settledBox(bar);
  const topmost = await page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.closest('.phone-nav') !== null, [
    barBox.x + barBox.width / 2,
    barBox.y + barBox.height / 2,
  ]);
  expect(topmost).toBe(true);

  // Another item replaces the sheet at once, with one dialog on screen; Board closes it.
  await item('Settings').tap();
  await expect(page.getByRole('dialog', { name: 'Settings' })).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(1);
  await item('Board').tap();
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('Settings and the archived tasks open as drawers, and the bulk archive asks in a drawer that cancels without a change', async ({ page, phone }) => {
  const ids = await phone.seed([{ title: 'Bar done', lane: 'done' }]);
  await phone.open(page);
  await phoneBar(page).getByRole('button', { name: 'Settings' }).tap();
  const settings = page.getByRole('dialog', { name: 'Settings' });
  await expect(settings).toBeVisible();
  await expect(settings).toHaveAttribute('data-slot', 'drawer-popup');
  await page.keyboard.press('Escape');
  await expect(settings).toBeHidden();

  await phoneBar(page).getByRole('button', { name: 'Archived tasks' }).tap();
  const list = page.getByRole('dialog', { name: 'Archived tasks' });
  await expect(list).toBeVisible();
  await expect(list).toHaveAttribute('data-slot', 'drawer-popup');
  await page.keyboard.press('Escape');
  await expect(list).toBeHidden();

  await laneTab(page, 'Done 1').tap();
  await page.getByRole('button', { name: 'Select and archive' }).tap();
  const drawer = page.getByRole('region', { name: 'Archive the picked completed tasks' });
  await expect(drawer).toBeVisible();
  await expect(drawer.getByRole('button', { name: 'Archive (1)' })).toBeVisible();
  await drawer.getByRole('button', { name: 'Cancel' }).tap();
  await expect(drawer).toBeHidden();
  expect(phone.show(ids['Bar done']).archivedAt).toBeNull();
});
