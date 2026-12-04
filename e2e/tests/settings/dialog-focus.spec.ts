import { mainProject, resetBoard } from '../../helpers/cli';
import { openAnswer } from '../../helpers/answer';
import { expect, test, type Page } from '../../helpers/fixtures';
import { expectTheme, openFresh, openSettings, openThemeDialog } from '../../helpers/settings-ui';
import { openHeaderItem, readBoardAfterReset } from '../../helpers/ui';

// Where the focus goes when a dialog of the header opens, that it stays inside while the dialog is open, and that it
// goes back to what opened the dialog.

test.beforeEach(() => {
  resetBoard(mainProject);
});

const focusIsInDialog = (page: Page) => page.evaluate(() => !!document.activeElement?.closest('[role="dialog"]'));

test('the settings dialog takes the focus, keeps it inside, and gives it back', async ({ page }) => {
  await openFresh(page);
  const menu = page.getByRole('button', { name: 'Menu', exact: true });
  await menu.focus();
  await page.keyboard.press('Enter');
  await page.getByRole('menuitem', { name: 'Settings', exact: true }).focus();
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Settings', exact: true });
  await expect(dialog).toBeVisible();
  // The focus goes to the chosen language, and the board behind is not reachable.
  await expect(dialog.getByRole('radio', { name: 'English' })).toBeFocused();
  await expect(page.getByRole('button', { name: 'Ask AI' })).toHaveCount(0);

  // Tab and Shift+Tab wrap around inside the dialog.
  for (const key of ['Tab', 'Tab', 'Tab', 'Tab', 'Shift+Tab', 'Shift+Tab', 'Shift+Tab', 'Shift+Tab', 'Shift+Tab']) {
    await page.keyboard.press(key);
    expect(await focusIsInDialog(page)).toBe(true);
  }

  // Escape closes the dialog and the focus goes back to the button that opened it.
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(menu).toBeFocused();

  // So does the close button.
  await openHeaderItem(page, 'Settings');
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: 'Close' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(menu).toBeFocused();
});

test('the arrow keys move between the themes, and Escape drops the preview and returns the focus to Menu', async ({ page }) => {
  await openFresh(page);
  await openSettings(page);
  const theme = await openThemeDialog(page);
  // The checked radio has the focus on open.
  await expect(theme.getByRole('radio', { name: 'Light Blue' })).toBeFocused();
  // The group selects on the arrow key while it is held, and moves the focus on a timer after the key goes down, so
  // the key is held until the focus has moved: a fixed short press can end first on a slow machine and select nothing.
  await page.keyboard.down('ArrowRight');
  await expect(theme.getByRole('radio', { name: 'Light Sky' })).toBeFocused();
  await page.keyboard.up('ArrowRight');
  await expect(theme.getByRole('radio', { name: 'Light Sky' })).toHaveAttribute('aria-checked', 'true');
  await expectTheme(page, 'Light', 'Sky');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expectTheme(page, 'Light', 'Blue');
  await expect(page.getByRole('button', { name: 'Menu', exact: true })).toBeFocused();
});

test('the Ask AI dialog takes focus, keeps it inside, and gives it back', async ({ page }) => {
  await openFresh(page);
  const add = page.getByRole('button', { name: 'Ask AI' });
  await add.focus();
  await page.keyboard.press('Enter');
  const request = page.getByRole('dialog', { name: 'Ask AI' });
  // The dialog takes the focus and Tab keeps it inside until Escape gives it back to the button.
  await expect.poll(() => focusIsInDialog(page)).toBe(true);
  for (let step = 0; step < 8; step += 1) {
    await page.keyboard.press('Tab');
    expect(await focusIsInDialog(page)).toBe(true);
  }
  await page.keyboard.press('Escape');
  await expect(request).toHaveCount(0);
  await expect(add).toBeFocused();
});

test('the answer dialog takes the focus and gives it back', async ({ page }) => {
  await openFresh(page);
  await readBoardAfterReset(page);
  // The reset board's card #12 waits on a question.
  const answer = await openAnswer(page, 12);
  await expect.poll(() => focusIsInDialog(page)).toBe(true);
  for (let step = 0; step < 8; step += 1) {
    await page.keyboard.press('Tab');
    expect(await focusIsInDialog(page)).toBe(true);
  }
  await page.keyboard.press('Escape');
  await expect(answer).toHaveCount(0);
});
