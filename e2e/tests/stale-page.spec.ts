import { expect, test } from '../helpers/fixtures';
import {
  rapOk,
  createEmptyProject,
  makeHome,
  removeHome,
  startServe,
  stopServe,
  type Serve,
} from '../helpers/rap';
import { fillRequest, openAskAi, sendRequest } from '../helpers/ask-ai';
import { openHeaderItem, waitForSync } from '../helpers/ui';

// This spec restarts its serve while a page is open, so its token goes out of date. It starts its own serve with
// its own data directory.
test.describe.configure({ mode: 'serial' });

let home: string;
let serve: Serve | undefined;

// Playwright resolves baseURL before beforeAll runs, so whichever comes first starts the serve.
async function ownServe(): Promise<Serve> {
  if (!serve) {
    home = makeHome('stale');
    createEmptyProject(home, 'Stale Board');
    // A request with no card needs an agent with the planning role; the first AI card registers one.
    rapOk('Stale Board', ['add', 'Seed', '--assignee', 'ai', '--actor', 'human'], home);
    serve = await startServe(home);
  }
  return serve;
}

test.use({ baseURL: async ({}, use) => use((await ownServe()).url) });
test.beforeAll(async () => {
  await ownServe();
});

test.afterAll(async () => {
  await stopServe(serve);
  removeHome(home);
});

const requests = (): string => rapOk('Stale Board', ['message', 'ls', '--type', 'request', '--status', 'all', '--json'], home).stdout;

for (let i = 0; i < 15; i++) test(`repeat ${i}: after a restart, a save from an open page asks for a reload, and the reload lets the same save go through`, async ({ page }) => {
  await page.goto('/');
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
  await stopServe(serve);
  serve = await startServe(home, serve!.port);

  const dialog = await openAskAi(page);
  await fillRequest(dialog, 'Typed before the reload');
  await dialog.getByRole('button', { name: 'Send request' }).click();

  // The page says it is out of date instead of only failing; the typed text stays on screen until the reload.
  // While the dialog is open the rest of the page is hidden from the accessibility tree, so the notice is found by its class.
  const notice = page.locator('.stale-page');
  await expect(notice).toContainText('This page is out of date');
  await expect(notice).toContainText('anything typed here is lost when you reload');
  expect(requests()).not.toContain('Typed before the reload');

  // Reloading the page loads the current token; the same save then goes through.
  await notice.getByText('Reload page').click();
  await page.waitForLoadState('load');
  await waitForSync(page);
  await expect(page.locator('.stale-page')).toHaveCount(0);
  const again = await openAskAi(page);
  await fillRequest(again, 'Saved after the reload');
  await sendRequest(again);
  expect(requests()).toContain('Saved after the reload');
});
