import { phoneBar } from '../../helpers/board-ui';
import { cliOk, mainProject, nextTaskId, resetBoard } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { clearVersions, planTask, releaseVersion, seedVersions } from '../../helpers/versions';

// The phone half of the planned-version spec: the planned version on a card, the version filter in the top bar, a new
// version listed from its sheet, and the release version. The PC board's half is in board/release-plan.spec.ts.
test.use({ viewport: { width: 390, height: 844 } });

test.afterEach(() => {
  clearVersions();
});

/**
 * Two versions and these cards, with `release` as the release version: the LOGIN epic's A (planned for v1.8.0), B, C and
 * D (not planned; D is in Doing), and E, a Todo card of no epic, planned for v1.9.0.
 */
async function seed(release: string | null): Promise<void> {
  clearVersions();
  resetBoard(mainProject);
  cliOk(mainProject, ['epic', 'add', 'LOGIN', '--name', 'Login work', '--actor', 'human']);
  const first = nextTaskId(mainProject);
  const ids = [0, 1, 2, 3, 4].map((offset) => first + offset);
  const add = (title: string, epic?: string) =>
    cliOk(mainProject, ['add', title, '--assignee', 'ai', '--actor', 'human', ...(epic ? ['--epic', epic] : [])]);
  add('Plan A login screen', 'LOGIN');
  add('Plan B reset mail', 'LOGIN');
  add('Plan C session', 'LOGIN');
  add('Plan D history', 'LOGIN');
  add('Plan E dark theme');
  cliOk(mainProject, ['mv', String(ids[3]), 'doing', '--actor', 'human', '--reason', 'Start']);
  await seedVersions(['v1.8.0', 'v1.9.0'], release);
  await planTask(ids[0] as number, 'v1.8.0');
  await planTask(ids[4] as number, 'v1.9.0');
}

const article = (page: Page, title: string) => page.getByRole('article', { name: new RegExp(title) });
const filterButton = (page: Page) => page.getByRole('button', { name: /^Version filter:/ });

async function open(page: Page): Promise<void> {
  await page.goto('/');
  await phoneBar(page).waitFor();
  await page.getByRole('tab', { name: /Todo/ }).click();
}

test('a card shows its planned version, and the filter starts on the release version', async ({ page }) => {
  await seed('v1.8.0');
  await open(page);
  await expect(article(page, 'Plan A login screen')).toContainText('Release version');
  // The filter starts on the release version: a card planned for another version is hidden, an unplanned one shows.
  await expect(filterButton(page)).toHaveAccessibleName('Version filter: v1.8.0');
  await expect(article(page, 'Plan E dark theme')).toHaveCount(0);
  await expect(article(page, 'Plan C session')).toHaveCount(1);
});

test('the sheet lists a new version without changing the filter or the release version', async ({ page }) => {
  await seed('v1.8.0');
  await open(page);
  const filter = filterButton(page);
  await filter.click();
  await page.getByLabel('New version').fill('v2.0.0');
  await page.getByRole('button', { name: 'Add this version to the project' }).click();
  await expect(page.getByRole('radio', { name: /^v2\.0\.0/ })).toBeVisible();
  // The release version carries a star; the option row has no role to hold it, so it is read from the radio's parent.
  await expect(page.getByRole('radio', { name: /^v1\.8\.0/ }).locator('..')).toContainText('\u2605');
  // The release version is the one shown, so there is no button that makes it the release version.
  await expect(page.getByRole('button', { name: /the release version$/ })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(filter).toHaveAccessibleName('Version filter: v1.8.0');
  expect(await releaseVersion()).toBe('v1.8.0');
});

test('All shows every version again, and the sheet makes the shown version the release version', async ({ page }) => {
  await seed('v1.8.0');
  await open(page);
  const filter = filterButton(page);
  // All shows every version's cards again; the Backlog is never filtered.
  await filter.click();
  await page.getByRole('radio', { name: 'All' }).click();
  await expect(filter).toHaveAccessibleName('Version filter: All');
  await expect(article(page, 'Plan E dark theme')).toHaveCount(1);
  expect(await releaseVersion()).toBe('v1.8.0');

  // Filter by another version and make it the release version from the sheet's last button.
  await filter.click();
  await page.getByRole('radio', { name: /^v1\.9\.0/ }).click();
  await expect(filter).toHaveAccessibleName('Version filter: v1.9.0');
  expect(await releaseVersion()).toBe('v1.8.0');
  await filter.click();
  await page.getByRole('button', { name: 'Make the shown v1.9.0 the release version' }).click();
  await expect.poll(releaseVersion).toBe('v1.9.0');
  await expect(filter).toHaveAccessibleName('Version filter: v1.9.0');
  await filter.click();
  await expect(page.getByRole('radio', { name: /^v1\.9\.0/ }).locator('..')).toContainText('\u2605');
  await expect(page.getByRole('button', { name: /the release version$/ })).toHaveCount(0);
  await page.getByRole('radio', { name: 'All' }).click();
  // A card's details show no planned version of their own on the phone.
  await article(page, 'Plan A login screen').getByRole('button', { name: 'Plan A login screen' }).click();
  await expect(page.getByText('Planned version')).toHaveCount(0);
});

test('the board does not scroll sideways with the filter, at 390px and 320px', async ({ page }) => {
  await seed('v1.8.0');
  await open(page);
  for (const width of [390, 320]) {
    await page.setViewportSize({ width, height: 844 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true);
  }
});
