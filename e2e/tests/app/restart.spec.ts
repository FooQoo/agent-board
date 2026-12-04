import { cliOk, connectFixtureAgent, createEmptyProject, defaultAcceptanceBody, projectId } from '../../helpers/cli';
import { fillRequest, openAskAi, sendRequest } from '../../helpers/ask-ai';
import { expect, test } from '../../helpers/own-serve';
import { openHeaderItem, waitForSync } from '../../helpers/ui';

// What a page open on the board does when its serve stops and starts again on the same address. Every test has a
// data area and a serve of its own (helpers/own-serve.ts), and the test itself stops and restarts that serve, so
// nothing waits on a serve another test uses.

test('stopping the serve shows Disconnected, and restarting it reconnects and fetches the latest', async ({ page, ownServe }) => {
  createEmptyProject(ownServe.home, 'Empty Board');
  await page.goto(`/?project=${projectId('Empty Board', ownServe.home)}`);
  await waitForSync(page);
  const status = page.getByRole('contentinfo').getByRole('status');
  await expect(status).toHaveText(/^Synced \d{2}:\d{2}$/);

  await ownServe.stop();
  // The time is a clock reading, so it is matched by its shape, not compared with the one shown before.
  await expect(status).toHaveText(/^Disconnected · Last synced \d{2}:\d{2}$/);
  // The last board stays on screen.
  await expect(page.getByText('No tasks yet.')).toBeVisible();
  await expect(page.getByRole('contentinfo')).toContainText('0 tasks');

  // The CLI still works while the serve is down, and the change waits for the screen.
  cliOk('Empty Board', ['add', 'Added while disconnected'], ownServe.home);

  // The same port, so the open page reconnects.
  await ownServe.restart();
  await expect(page.getByRole('button', { name: /^#1 AI 0\/1 Added while disconnected / })).toBeVisible({ timeout: 30_000 });
  await expect(status).toHaveText(/^Synced \d{2}:\d{2}$/);
  await expect(page.getByRole('contentinfo')).toContainText('1 task');
  await expect(page.getByText('No tasks yet.')).toHaveCount(0);

  // Live updates work again after the reconnect.
  cliOk('Empty Board', ['add', 'Added after reconnecting'], ownServe.home);
  await expect(page.getByRole('button', { name: /^#2 AI 0\/1 Added after reconnecting / })).toBeVisible();
});

test('after a restart, a save from an open page asks for a reload, and the reload lets the same save go through', async ({
  page,
  ownServe,
}) => {
  const home = ownServe.home;
  createEmptyProject(home, 'Stale Board');
  // A request with no card needs an agent with the planning role; the first AI card registers one.
  cliOk('Stale Board', ['add', 'Seed', '--assignee', 'ai', '--actor', 'human'], home);
  const requests = (): string => cliOk('Stale Board', ['message', 'ls', '--type', 'request', '--status', 'all', '--json'], home).stdout;

  await page.goto(`/?project=${projectId('Stale Board', home)}`);
  await waitForSync(page);

  // "Synced" shows while the page is still fetching the code of its dialogs. A fetch the restart cuts off fails
  // the page (a blank screen), so first use the dialogs until their code is here.
  await openHeaderItem(page, 'Settings');
  const settings = page.getByRole('dialog', { name: 'Settings' });
  await expect(settings).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(settings).toBeHidden();
  const warm = await openAskAi(page);
  await page.keyboard.press('Escape');
  await expect(warm).toBeHidden();

  // The serve is restarted: this page still holds the token of the earlier server.
  await ownServe.restart();

  const dialog = await openAskAi(page);
  await fillRequest(dialog, 'Typed before the reload');
  await dialog.getByRole('button', { name: 'Send request' }).click();

  // The page says it is out of date instead of only failing; the typed text stays on screen until the reload.
  // The notice is an alert shown above any open dialog. Its class is the fallback in case the open dialog hides the
  // page's other content from the accessibility tree; both locate the same element.
  const notice = page.getByRole('alert').filter({ hasText: 'This page is out of date' }).or(page.locator('.stale-page'));
  await expect(notice).toContainText('This page is out of date');
  await expect(notice).toContainText('anything typed here is lost when you reload');
  expect(requests()).not.toContain('Typed before the reload');

  // Reloading the page loads the current token; the same save then goes through.
  await notice.getByRole('button', { name: 'Reload page' }).click();
  await waitForSync(page);
  await expect(notice).toHaveCount(0);
  const again = await openAskAi(page);
  await fillRequest(again, 'Saved after the reload');
  await sendRequest(again);
  expect(requests()).toContain('Saved after the reload');
});

test('the history of a card shows in the phone details after the serve restarts', async ({ page, ownServe }) => {
  const home = ownServe.home;
  createEmptyProject(home, 'Phone History');
  const added = JSON.parse(
    cliOk('Phone History', ['add', 'History after restart', `--desc=${defaultAcceptanceBody}Body.`, '--assignee', 'ai', '--actor', 'human', '--json'], home).stdout,
  ) as { task: { id: number } };
  connectFixtureAgent(home, 'Phone History');
  cliOk('Phone History', ['mv', String(added.task.id), 'doing', '--actor', 'human', '--reason', 'Start the real task'], home);

  await ownServe.restart();
  await page.setViewportSize({ width: 375, height: 812 });
  await page.goto(`/?project=${projectId('Phone History', home)}`);
  // The phone shows one lane at a time; the task is in Doing.
  await page.getByRole('tab', { name: /^Doing/ }).click();
  const card = page.getByRole('article', { name: /History after restart/ });
  await card.getByRole('button', { name: 'History after restart', exact: true }).click();
  const drawer = page.getByRole('dialog', { name: 'History after restart' });
  await drawer.getByRole('tab', { name: 'History', exact: true }).click();
  await expect(drawer.getByRole('tabpanel')).toContainText('Start the real task');
});
