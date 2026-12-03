import { expect, test, type Locator, type Page } from '../helpers/fixtures';
import { mainProject, resetBoard } from '../helpers/cli';
import { openHeaderMenu, readBoardAfterReset } from '../helpers/ui';
import { answerButton, openListButton } from '../helpers/answer';
import { openAskAi } from '../helpers/ask-ai';

// An iPad held upright: the desktop layout, a finger as the pointer, and the detail panel open.
test.use({ viewport: { width: 834, height: 1194 }, hasTouch: true, isMobile: true });

test.beforeEach(async ({ page }) => {
  resetBoard(mainProject);
  await page.goto('/');
  await expect(page.getByRole('contentinfo').getByRole('status')).toHaveText(/^Synced/);
  await readBoardAfterReset(page);
});

/** A finger needs 44px: the box of the control is at least that high and wide (a dialog may still be zooming in). */
async function expectFingerSized(locator: Locator, label: string) {
  await expect
    .poll(async () => {
      const box = await locator.boundingBox();
      return box ? Math.min(box.width, box.height) : 0;
    }, { message: `${label} is at least 44px` })
    .toBeGreaterThanOrEqual(43.5);
}

const openCard = async (page: Page, id: number) => {
  await page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) }).first().click();
  await expect(page.locator('.detail__close')).toBeVisible();
};

test('opening the Ask AI dialog leaves the software keyboard down', async ({ page }) => {
  const dialog = await openAskAi(page);
  await expect.poll(() => dialog.evaluate((el) => el.contains(document.activeElement))).toBe(true);
  const focused = await page.evaluate(() => {
    const active = document.activeElement as HTMLElement | null;
    return {
      tag: active?.tagName,
      editable: active?.isContentEditable === true,
    };
  });
  expect(['INPUT', 'TEXTAREA']).not.toContain(focused.tag);
  expect(focused.editable).toBe(false);
});

test('the header, the band, the detail panel and the dialogs have finger-sized controls', async ({
  page,
}) => {
  const header = page.getByRole('banner');
  await expectFingerSized(header.getByRole('button', { name: 'Ask AI' }), 'Ask AI');
  await expectFingerSized(header.getByRole('button', { name: 'Menu' }), 'Menu');
  await expectFingerSized(header.locator('.project-switcher'), 'project switcher');
  expect((await header.boundingBox())?.height).toBe(56);
  // The upright iPad has the PC layout, so the project switcher opens its dropdown menu.
  await header.locator('.project-switcher').click();
  const projects = page.getByRole('menu');
  await expectFingerSized(projects.getByRole('menuitemradio').first(), 'project menu item');
  await page.keyboard.press('Escape');
  await expect(projects).toHaveCount(0);

  await expectFingerSized(openListButton(page), 'Questions & requests');

  await openCard(page, 16);
  await expectFingerSized(page.locator('.detail__close'), 'detail close');
  await expectFingerSized(page.locator('.detail__tool').first(), 'detail tool');
  for (const tab of await page.locator('.detail__tab').all()) {
    expect((await tab.boundingBox())?.height).toBeGreaterThanOrEqual(43.5);
  }

  const menu = await openHeaderMenu(page);
  await expectFingerSized(menu.getByRole('menuitem').first(), 'menu item');
  await menu.getByRole('menuitem', { name: 'Settings' }).click();
  const settings = page.getByRole('dialog', { name: 'Settings' });
  await expectFingerSized(settings.locator('.modal__close'), 'modal close');
  // A language is chosen by its whole labelled box, not by the small circle inside it.
  await expect(settings.getByRole('radio')).toHaveCount(2);
  for (const option of await settings.locator('.language-choices__option').all()) {
    await expectFingerSized(option, 'language option');
  }
  await settings.getByRole('button', { name: 'Change', exact: true }).click();
  const theme = page.getByRole('dialog', { name: 'Color theme' });
  await expectFingerSized(theme.locator('.modal__close'), 'theme dialog close');
  for (const tile of await theme.getByRole('radio').all()) {
    await expectFingerSized(tile, 'theme tile');
  }
});

test('a pending card keeps its badge and its answer button whole beside the open panel', async ({
  page,
}) => {
  await openCard(page, 16);
  const pending = page.locator('.card--pending').first();
  await expect(pending).toBeVisible();
  const badge = pending.locator('.status-label');
  await expect(badge).toHaveText(/Awaiting answer/);
  expect(await badge.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
  const button = answerButton(page, 12);
  await expect(button).toBeVisible();
  expect(await button.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
  expect(await button.evaluate((el) => el.scrollHeight <= el.clientHeight + 1)).toBe(true);
});
