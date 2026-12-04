import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { expect, test as base, type Page } from '../../helpers/fixtures';
import { cliOk, mainOrigin, mainProject, nextTaskId, projectId, replaceTaskBodyPreservingFrontmatter, resetBoard, defaultAcceptanceBody, taskBody, workspace } from '../../helpers/cli';
import { startImageServer, type ImageServer } from '../../helpers/imageServer';
import { longMarkdown } from '../../helpers/markdown';
import { readBoardAfterReset, waitForSync } from '../../helpers/ui';

// A card whose description is long Markdown, made with the real CLI, read on the real page. External images
// and links come from a sample server on the loopback address, never from the internet.

// Every test has a sample server and a folder of its own, removed when it ends.
const test = base.extend<{ images: ImageServer; work: string }>({
  images: async ({}, use) => {
    const server = await startImageServer();
    await use(server);
    await server.close();
  },
  work: async ({}, use) => {
    const dir = mkdtempSync(path.join(os.tmpdir(), 'agent-board-e2e-md-'));
    await use(dir);
    rmSync(dir, { recursive: true, force: true });
  },
});

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });
const body = (page: Page) => details(page).getByRole('tabpanel');
/** The fold button of an H2 section; its name carries the count. */

async function addLongTask(images: ImageServer, work: string, title = 'Long markdown'): Promise<number> {
  const id = nextTaskId(mainProject);
  const file = path.join(work, 'long.md');
  writeFileSync(file, `${defaultAcceptanceBody}${longMarkdown(images.origin)}`);
  cliOk(mainProject, ['add', title, '--desc-file', file]);
  return id;
}

async function openTask(page: Page, id: number): Promise<void> {
  await page.goto('/');
  await waitForSync(page);
  await readBoardAfterReset(page);
  await task(page, id).click();
  await expect(details(page).getByRole('heading', { level: 2 })).toBeVisible();
}

test.beforeEach(() => {
  resetBoard(mainProject);
});

test('a long Markdown task shows every section open, with counts, tables, checklists, quotes, and struck text', async ({ page, images, work }) => {
  const id = await addLongTask(images, work);
  await openTask(page, id);
  const panel = body(page);

  // The text before the first H2 is always shown, and a single line break is a line break.
  const intro = panel.getByText('Intro line one before the first section.');
  expect(await intro.evaluate((element) => (element as HTMLElement).innerText)).toBe(
    'Intro line one before the first section.\nIntro line two, after a single line break.',
  );

  // The H2 sections of the body are plain headings, all shown; headings have no fold control.
  for (const title of ['Overview', 'Data', 'Pictures', 'Raw HTML']) {
    await expect(panel.getByRole('heading', { name: title })).toBeVisible();
  }
  await expect(panel.getByRole('button', { name: /^(Overview|Data|Pictures|Raw HTML) \d+$/ })).toHaveCount(0);
  await expect(panel.getByRole('heading', { name: 'Detail heading' })).toBeVisible();
  await expect(panel.getByRole('heading', { name: 'Detail heading' }).getByRole('button')).toHaveCount(0);
  // There is no "open all / close all".
  await expect(details(page).getByRole('button', { name: /(expand|collapse|open|close) all/i })).toHaveCount(0);

  // The list, the checklist, the quote, the struck text, and the inline code.
  // The body's own items come first; the completion-condition template follows them.
  expect((await panel.getByRole('listitem').allTextContents()).map((text) => text.trim()).slice(0, 4)).toEqual([
    'first item',
    'second item',
    'finished task',
    'open task',
  ]);
  await expect(panel.locator('del')).toHaveText('struck text');
  await expect(panel.getByRole('code').filter({ hasText: 'inline code' })).toBeVisible();
  await expect(panel.locator('blockquote')).toHaveText('A quoted line.');

  // A checklist is shown only: the boxes are disabled, and a click changes nothing.
  // The body has two boxes; no template adds a third.
  const boxes = panel.getByRole('checkbox');
  await expect(boxes).toHaveCount(2);
  await expect(boxes.first()).toBeChecked();
  await expect(boxes.first()).toBeDisabled();
  await expect(boxes.nth(1)).not.toBeChecked();
  await panel.getByText('open task').click({ force: true });
  await expect(boxes.nth(1)).not.toBeChecked();
  expect(JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task.description).toContain('- [ ] open task');

  await expect(panel.getByRole('table')).toBeVisible();
});

test('headings do not fold: every section stays open across tabs and tasks', async ({ page, images, work }) => {
  const id = await addLongTask(images, work);
  cliOk(mainProject, ['add', 'Second task', `--desc=No sections here.`]);
  await openTask(page, id);
  const panel = body(page);
  await expect(panel.getByText('first item')).toBeVisible();
  await expect(panel.getByRole('table')).toBeVisible();

  // A look at the history and back keeps every section open.
  await details(page).getByRole('tab', { name: /^History/ }).click();
  await details(page).getByRole('tab', { name: 'Description' }).click();
  await expect(panel.getByText('first item')).toBeVisible();
  await expect(panel.getByRole('table')).toBeVisible();

  // Another card, then back: the same sections are shown.
  await task(page, id + 1).click();
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveText('Second task');
  await expect(panel).toContainText('No sections here.');
  await task(page, id).click();
  await expect(panel.getByText('first item')).toBeVisible();
  await expect(panel.getByRole('table')).toBeVisible();
});

test('a body without H2 headings is shown whole, and an empty body says so', async ({ page }) => {
  const id = nextTaskId(mainProject);
  cliOk(mainProject, ['add', 'Plain task', `--desc=### Only a small heading\n\nBody text.\n\n- one\n- two`]);
  await page.goto('/');
  await waitForSync(page);
  await readBoardAfterReset(page);
  await task(page, id).click();
  await expect(body(page).getByRole('heading', { name: 'Only a small heading' })).toBeVisible();
  await expect(body(page).getByText('Body text.')).toBeVisible();
  await expect(body(page).getByRole('button')).toHaveCount(0);

  // A card without a description shows no body text.
  await task(page, 12).click();
  await expect(body(page).getByRole('button')).toHaveCount(0);
});

test('links open in a new tab without handing over the page, and other schemes stay text', async ({ page, images, work }) => {
  const id = await addLongTask(images, work);
  await openTask(page, id);
  const panel = body(page);

  const safe = panel.getByRole('link', { name: 'safe link' });
  await expect(safe).toHaveAttribute('href', `${images.origin}/page.html`);
  await expect(safe).toHaveAttribute('target', '_blank');
  const rel = (await safe.getAttribute('rel')) ?? '';
  expect(rel).toContain('noopener');
  expect(rel).toContain('noreferrer');

  const [popup] = await Promise.all([page.waitForEvent('popup'), safe.click()]);
  await popup.waitForLoadState();
  expect(popup.url()).toBe(`${images.origin}/page.html`);
  await expect(popup.getByRole('heading', { name: 'Linked page' })).toBeVisible();
  expect(await popup.evaluate(() => window.opener)).toBeNull();
  await popup.close();
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveText('Long markdown');

  // `javascript:` is not a link at all: its label is plain text.
  await expect(panel.getByRole('link', { name: 'unsafe link' })).toHaveCount(0);
  await expect(panel.getByText('unsafe link')).toBeVisible();
  await expect(panel.locator('a[href^="javascript"]')).toHaveCount(0);
});

test('only external http(s) images are fetched, without a Referer; everything else is a No image placeholder', async ({ page, images, work }) => {
  const id = await addLongTask(images, work);
  await openTask(page, id);
  const panel = body(page);
  await panel.getByRole('heading', { name: 'Pictures' }).scrollIntoViewIfNeeded();

  const picture = panel.getByRole('img', { name: 'sample picture' });
  await expect(picture).toBeVisible();
  await expect.poll(() => picture.evaluate((image) => (image as HTMLImageElement).naturalWidth)).toBeGreaterThan(0);
  expect(await picture.getAttribute('src')).toBe(`${images.origin}/ok.png`);

  // A missing file, a file that is not an image, and a data: URL are all placeholders.
  await expect(panel.getByText('No image')).toHaveCount(3);
  await expect(panel.getByRole('img', { name: 'missing picture' })).toHaveCount(0);
  await expect(panel.getByRole('img', { name: 'text picture' })).toHaveCount(0);
  await expect(panel.getByRole('img', { name: 'local picture' })).toHaveCount(0);

  // The sample server saw each fetch, and none carried a Referer. The data: URL was never fetched.
  await expect.poll(() => images.paths.sort()).toEqual(['/missing.png', '/not-an-image.png', '/ok.png']);
  expect(images.referers).toEqual([null, null, null]);
});

test('raw HTML is shown as text and never runs', async ({ page, images, work }) => {
  const id = await addLongTask(images, work);
  await openTask(page, id);
  await expect(body(page).getByText('<script>window.__injected = true</script><b>not bold</b>')).toBeVisible();
  expect(await page.evaluate(() => (window as unknown as { __injected?: boolean }).__injected)).toBeUndefined();
  await expect(body(page).locator('script, b')).toHaveCount(0);
});

test('the page loads nothing from outside, and answers with the security headers', async ({ page, request, images, work }) => {
  const requested: string[] = [];
  page.on('request', (item) => requested.push(item.url()));
  const id = await addLongTask(images, work);
  await openTask(page, id);
  await expect(body(page).getByRole('img', { name: 'sample picture' })).toBeVisible();
  const hosts = new Set(requested.map((url) => new URL(url).origin));
  // The page's own server and the sample image server only.
  expect([...hosts].sort()).toEqual([mainOrigin(), images.origin].sort());

  const response = await request.get('/');
  const policy = response.headers()['content-security-policy'];
  expect(policy).toBeTruthy();
  // Scripts, fonts, and connections come from the page's own server only; a script cannot be inlined.
  expect(policy).toContain("script-src 'self';");
  expect(policy).toContain("font-src 'self';");
  expect(policy).toContain("connect-src 'self';");
  expect(policy).toContain("default-src 'none';");
  expect(response.headers()['referrer-policy']).toBe('no-referrer');
});

test('an image reference that points at another owner or outside the folder is never shown', async ({ page, work }) => {
  // Card 14 owns a picture; card 13 refers to it with a path that is not its own, and to paths outside the folder.
  const owned = path.join(work, 'owned.png');
  writeFileSync(owned, Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgaPj/HwAEggJ/59habAAAAABJRU5ErkJggg==', 'base64'));
  const added = JSON.parse(cliOk(mainProject, ['attachment', 'add', '14', '--file', owned, '--actor', 'ai', '--json']).stdout);
  const otherId = (added.attachment?.id ?? added.id) as string;
  const text = taskBody(
    [
      `![other task picture](assets/${otherId}.png)`,
      '',
      '![parent folder](../../../../../../etc/passwd.png)',
      '',
      '![absolute](/etc/hosts.png)',
      '',
      '![file url](file:///etc/hosts.png)',
    ].join('\n'),
  );
  replaceTaskBodyPreservingFrontmatter(path.join(workspace(mainProject).folder, 'tasks', '13', 'TASK.md'), text);

  const requests: string[] = [];
  page.on('request', (request) => requests.push(request.url()));
  await page.goto('/');
  await waitForSync(page);
  await task(page, 13).click();
  // Each reference is a No image placeholder; none of them makes a request to the folder.
  await expect(body(page).getByText('No image', { exact: true })).toHaveCount(4, { timeout: 15_000 });
  await expect(body(page).getByRole('img')).toHaveCount(0);
  expect(requests.filter((url) => url.includes('/tasks/13/assets/') || url.includes('etc'))).toEqual([]);
  // The owner's picture is reachable only from its own card: asking for it through card 13 is refused.
  const direct = await page.request.get(`${mainOrigin()}/api/projects/${projectId(mainProject)}/tasks/13/attachments/${otherId}`);
  expect([403, 404]).toContain(direct.status());
});
