import { cliOk, createEmptyProject, projectId } from '../../helpers/cli';
import { expect, request as playwrightRequest, test } from '../../helpers/remote';
import { openHeaderItem } from '../../helpers/ui';

// The phone lists the PC's projects and switches between them through the entrance, and a tablet-wide page gets the PC
// board without the remote connection settings. Each test has an entrance and a data area of its own, with the sample
// board in `agent-board` and a second project, `Beta`, with one Todo card.
test.use({ viewport: { width: 375, height: 812 }, locale: 'en-US', timezoneId: 'UTC' });

test.beforeEach(({ remote }) => {
  createEmptyProject(remote.home, 'Beta');
  cliOk('Beta', ['add', 'Beta only card', '--assignee', 'human', '--actor', 'human'], remote.home);
});

test('the phone lists the projects and switches between them as the PC does', async ({ page, remote }) => {
  const entrance = await remote.start();
  await entrance.open(page, remote.phoneUrl(entrance));
  await expect(page.getByRole('article', { name: /Implement task moves/ })).toBeVisible();
  await expect(page.getByRole('article', { name: /Beta only card/ })).toHaveCount(0);

  // The project menu lists every project of the PC, and choosing one shows its board and its address. The switcher is
  // the project name in the top bar; it has no name of its own that tells it from a card.
  const switcher = page.locator('header .project-switcher');
  await expect(switcher).toContainText('agent-board');
  await switcher.click();
  const menu = page.getByRole('dialog', { name: 'Projects' });
  for (const name of ['agent-board', 'Beta']) await expect(menu.getByRole('radio', { name })).toBeVisible();
  await menu.getByRole('radio', { name: 'Beta' }).click();
  await page.getByRole('tab', { name: /^Todo/ }).click();
  await expect(page.getByRole('article', { name: /Beta only card/ })).toBeVisible();
  await expect(page.getByRole('article', { name: /Implement task moves/ })).toHaveCount(0);
  await expect(page).toHaveURL(new RegExp(`[?&]project=${projectId('Beta', remote.home)}`));
  await expect(switcher).toContainText('Beta');
});

test('the board API behind the session is the only way in, and the bare address is the board', async ({ page, remote }) => {
  const entrance = await remote.start();
  await entrance.open(page, remote.phoneUrl(entrance));
  await expect(page.getByRole('article', { name: /Implement task moves/ })).toBeVisible();
  const bare = await playwrightRequest.newContext();
  expect((await bare.get(`${entrance.phoneOrigin}/api/projects`)).status()).toBe(401);
  // The bare origin is the board's own page, not a forward to another address.
  const root = await bare.fetch(`${entrance.phoneOrigin}/`, { maxRedirects: 0 });
  expect(root.status()).toBe(200);
  await bare.dispose();
});

test('a tablet-wide page through the entrance shows the PC board without the remote connection settings', async ({ page, remote }) => {
  // An iPad is wide enough for the PC layout; the connection is started and stopped on the computer.
  const entrance = await remote.start();
  await page.setViewportSize({ width: 1180, height: 820 });
  // `entrance.open` narrows a wide window to a phone, so the page is opened and unlocked by hand.
  await page.goto(remote.phoneUrl(entrance));
  await entrance.unlockPage(page);
  await expect(page.getByRole('button', { name: /^#11(?!\d)/ })).toBeVisible();
  await openHeaderItem(page, 'Settings');
  const settings = page.getByRole('dialog', { name: 'Settings' });
  await expect(settings).toBeVisible();
  await expect(settings.getByRole('button', { name: 'Notification settings' })).toBeVisible();
  await expect(settings.getByText('Remote connection', { exact: true })).toHaveCount(0);
});
