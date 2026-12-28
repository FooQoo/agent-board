import { createEmptyProject, projectId } from '../../helpers/cli';
import { expect, test } from '../../helpers/own-serve';
import { openHeaderItem, waitForSync } from '../../helpers/ui';

// The "Notifications" row of the settings dialog opens a dialog of its own. The choices are
// saved at once through the real server, and the settings list no longer holds them. The test has a serve and a data
// area of its own, so the saved choices start at their defaults and stay with it.

test.beforeEach(async ({ page, ownServe }) => {
  createEmptyProject(ownServe.home, 'Notify Board');
  await page.goto(`/?project=${projectId('Notify Board', ownServe.home)}`);
  await waitForSync(page);
});

test('the row opens the notification dialog, a choice is saved, and closing returns focus to the board', async ({ page }) => {
  await openHeaderItem(page, 'Settings');
  const settings = page.getByRole('dialog', { name: 'Settings' });
  // The settings list has the row, not the notification checkboxes. (The Mode section has its own
  // schedule checkbox, so only the notification choices are counted.)
  await expect(settings.getByRole('checkbox', { name: /^(Results|History additions|Periodic summary)/ })).toHaveCount(0);
  await settings.getByRole('button', { name: 'Notification settings' }).click();
  await expect(settings).toHaveCount(0);

  const dialog = page.getByRole('dialog', { name: 'Notifications' });
  await expect(dialog).toBeVisible();
  // The defaults: results and the periodic summary. The board no longer offers a questions kind.
  await expect(dialog.getByRole('checkbox', { name: /^Results/ })).toBeChecked();
  await expect(dialog.getByRole('checkbox', { name: /^Questions that need/ })).toHaveCount(0);
  const history = dialog.getByRole('checkbox', { name: /^History additions/ });
  await expect(history).not.toBeChecked();
  await history.click();
  await expect(history).toBeChecked();

  // Saved on the server: the settings answer with the choice, and a reload shows the same.
  await expect
    .poll(async () => JSON.stringify(await (await page.request.get('/api/notification-settings')).json()))
    .toContain('"history":true');
  await page.reload();
  await openHeaderItem(page, 'Settings');
  await page.getByRole('button', { name: 'Notification settings' }).click();
  await expect(page.getByRole('dialog', { name: 'Notifications' }).getByRole('checkbox', { name: /^History additions/ })).toBeChecked();

  // Closing the dialog returns directly to the board without reopening Settings, and gives focus to the menu.
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Menu', exact: true })).toBeFocused();
});
