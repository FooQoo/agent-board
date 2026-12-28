import { openFreshBoard } from '../../helpers/board-ui';
import { mainProject, projectId } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { waitForSync } from '../../helpers/ui';

// One app serves both layouts: below 768px the board shows the phone screen, at and above it the lanes.

const PHONE = { width: 390, height: 844 };
const DESKTOP = { width: 1280, height: 900 };

const lane = (page: Page, name: string) => page.getByRole('region', { name });
const phoneTabs = (page: Page) => page.getByRole('tablist', { name: 'Lanes' });

test('a phone-width window shows the phone screen and the project the PC showed', async ({ page }) => {
  await page.setViewportSize(DESKTOP);
  await openFreshBoard(page);

  await page.setViewportSize(PHONE);
  await expect(phoneTabs(page)).toBeVisible();
  await expect(lane(page, 'Doing')).toHaveCount(0);
  // The project the PC showed is the one on the phone.
  await expect(page.getByRole('button', { name: 'agent-board' })).toBeVisible();
  expect(new URL(page.url()).searchParams.get('project')).toBe(projectId(mainProject));

  // The phone shows one lane at a time; #13 is in Doing.
  await page.getByRole('tab', { name: /^Doing / }).click();
  await expect(page.getByRole('article', { name: /Check the board display/ })).toBeVisible();
});

test('the lanes return when the window grows to desktop width', async ({ page }) => {
  await page.setViewportSize(PHONE);
  await openFreshBoard(page);
  await expect(phoneTabs(page)).toBeVisible();
  await page.setViewportSize(DESKTOP);
  await expect(lane(page, 'Doing')).toBeVisible();
  await expect(phoneTabs(page)).toHaveCount(0);
  await waitForSync(page);
});

test('the layout changes at 768px: 767px shows the phone screen and 768px the lanes', async ({ page }) => {
  await page.setViewportSize({ width: 767, height: 900 });
  await openFreshBoard(page);
  await expect(phoneTabs(page)).toBeVisible();
  await expect(lane(page, 'Doing')).toHaveCount(0);

  await page.setViewportSize({ width: 768, height: 900 });
  await expect(lane(page, 'Doing')).toBeVisible();
  await expect(phoneTabs(page)).toHaveCount(0);
  await waitForSync(page);
});

// The sheets and lanes never overflow the window sideways, whatever its width.
for (const width of [320, 390, 767, 1024, 1280]) {
  test(`the board does not scroll sideways in a ${width}px window`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await openFreshBoard(page);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true);
  });
}
