import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { expect, test, type Page } from '../helpers/fixtures';
import { cliOk, mainProject, nextTaskId, resetBoard } from '../helpers/cli';
import { startImageServer, type ImageServer } from '../helpers/imageServer';
import { openAskAi } from '../helpers/ask-ai';
import { readBoardAfterReset, servedCard, waitForServedChange, waitForSync } from '../helpers/ui';
import { putDraft } from '../helpers/drafts';
import { answerButton, sendAnswer } from '../helpers/answer';
import { closeMessages } from '../helpers/answer-flow';

// Opening a task reads its text, conditions, log and epic once, so every tab shows at once. A status
// change reads the Summary and the history again but not the text. The details panel beside the board
// follows the stream while it is open; a dialog holds it back while it is open and for 3 seconds after,
// while a save or an answer shows at once.

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const lane = (page: Page, name: string) => page.getByRole('region', { name });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

interface Seen {
  path: string;
  query: string;
}

/** Every request the page makes to the Summary and Detail routes, in order. */
function watch(page: Page): Seen[] {
  const seen: Seen[] = [];
  page.on('request', (req) => {
    const url = new URL(req.url());
    if (/\/(summary|detail)$/.test(url.pathname)) seen.push({ path: url.pathname, query: url.search });
  });
  return seen;
}
const summaries = (seen: Seen[]) => seen.filter((r) => r.path.endsWith('/summary'));
const sectionReads = (seen: Seen[], id: number, section: 'document' | 'history') =>
  seen.filter((r) => r.path.endsWith(`/tasks/${id}/detail`) && r.query.includes(section));

let images: ImageServer;
let work: string;

test.beforeAll(async () => {
  images = await startImageServer();
  work = mkdtempSync(path.join(os.tmpdir(), 'agent-board-e2e-pc-'));
});

test.afterAll(async () => {
  await images?.close();
  if (work) rmSync(work, { recursive: true, force: true });
});

test.beforeEach(async ({ page }) => {
  resetBoard(mainProject);
  await page.goto('/');
  await waitForSync(page);
  await readBoardAfterReset(page);
});

test('a status change reads the Summary and the history again, and the document is not read again', async ({ page }) => {
  // The first move to Doing adds the default final result plan to the text, which changes the document.
  // Do that move before the page reads the card, so the move under test leaves the document as it is.
  const served = await servedCard(16);
  cliOk(mainProject, ['mv', '16', 'doing', '--actor', 'ai', '--reason', 'Prepared the plan.']);
  cliOk(mainProject, ['mv', '16', 'todo', '--actor', 'human', '--reason', 'Back to Todo.']);
  // The serve learns of the two moves from its file watcher. A page that loaded before then would be told of
  // them after it opened the task, and read the document again, which is right but not what this test counts.
  await waitForServedChange(16, served, 'todo');
  await page.reload();
  await waitForSync(page);
  await expect(lane(page, 'Todo').getByRole('button', { name: /^#16 / })).toBeVisible();
  const seen = watch(page);
  await task(page, 16).click();
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveText('Refine the empty board');
  // Opening the task reads its text and its history together, once; the tabs only choose what is shown.
  await expect.poll(() => sectionReads(seen, 16, 'document').length).toBe(1);
  expect(sectionReads(seen, 16, 'history')).toHaveLength(1);
  await details(page).getByRole('tab', { name: /^History/ }).click();
  await expect(details(page).getByRole('tabpanel').getByRole('listitem').first()).toBeVisible();
  expect(sectionReads(seen, 16, 'history')).toHaveLength(1);
  const before = {
    summaries: summaries(seen).length,
    documents: sectionReads(seen, 16, 'document').length,
    histories: sectionReads(seen, 16, 'history').length,
  };

  // The open panel does not hold the stream's update back: the card moves and the history is read again.
  cliOk(mainProject, ['mv', '16', 'doing', '--actor', 'ai', '--reason', 'Started the work.']);
  await expect(lane(page, 'Doing').getByRole('button', { name: /^#16 / })).toBeVisible({ timeout: 5_000 });
  await expect.poll(() => sectionReads(seen, 16, 'history').length).toBeGreaterThan(before.histories);
  expect(summaries(seen).length).toBeGreaterThan(before.summaries);
  await expect(details(page).getByRole('tabpanel').getByRole('listitem').first()).toContainText('Started the work.');
  await details(page).getByRole('button', { name: 'Close details' }).click();

  // Opened again, the new history is there, and the document read before is shown again without a new read.
  await task(page, 16).click();
  await details(page).getByRole('tab', { name: /^History/ }).click();
  await expect(details(page).getByRole('tabpanel').getByRole('listitem').first()).toContainText('Started the work.');
  await expect(details(page).getByRole('tab', { name: /^History [0-9]+$/ })).toBeVisible();
  await details(page).getByRole('tab', { name: 'Description' }).click();
  await expect(details(page).getByRole('tabpanel')).not.toBeEmpty();
  expect(sectionReads(seen, 16, 'document')).toHaveLength(before.documents);
});

test('a task nobody opened is not read, and opening a task reads its epic once, for every task of that epic', async ({ page }) => {
  const seen = watch(page);
  await expect(lane(page, 'Todo').getByRole('button').first()).toBeVisible();
  expect(seen.filter((r) => r.path.includes('/detail'))).toEqual([]);

  // Task 12 belongs to no epic in the seed; give a task one through the CLI and show it after a refresh.
  const id = nextTaskId(mainProject);
  const plan = path.join(work, 'plan.md');
  writeFileSync(plan, 'The epic plan.');
  cliOk(mainProject, ['epic', 'add', 'TEST-EPIC', '--name', 'Test epic', '--color', '#2563EB', '--actor', 'human']);
  cliOk(mainProject, ['epic', 'edit', 'TEST-EPIC', '--document-file', plan]);
  cliOk(mainProject, ['add', 'In an epic', `--desc=Body.`, '--epic', 'TEST-EPIC']);
  await readBoardAfterReset(page);
  expect(seen.filter((r) => r.path.includes('/detail'))).toEqual([]);
  // Opening the task reads its epic too, once, so the Epic tab shows at once.
  await task(page, id).click();
  await expect(details(page).getByRole('tabpanel')).toContainText('Body.');
  const epicReads = () => seen.filter((r) => r.path.includes('/epics/TEST-EPIC/detail')).length;
  await expect.poll(epicReads).toBe(1);

  await details(page).getByRole('tab', { name: /^Epic/ }).click();
  await expect(details(page).getByRole('tabpanel')).toContainText('The epic plan.');
  expect(epicReads()).toBe(1);

  // Another tab and back, and the same epic from a second task: no new read.
  await details(page).getByRole('tab', { name: 'Description' }).click();
  await details(page).getByRole('tab', { name: /^Epic/ }).click();
  await expect(details(page).getByRole('tabpanel')).toContainText('The epic plan.');
  expect(epicReads()).toBe(1);
});

// I-028: an agent's progress shows on the board while a person reads a task's details beside it.
test('the details panel does not hold updates; a dialog holds them while open and for 3 seconds after', async ({ page, context }) => {
  await task(page, 8).click();
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveText('Initialize the board');

  // A change from the CLI reaches the board while the panel is open, and the panel stays open.
  cliOk(mainProject, ['mv', '16', 'doing']);
  await expect(lane(page, 'Doing').getByRole('button', { name: /^#16 / })).toBeVisible({ timeout: 5_000 });
  await expect(lane(page, 'Todo').getByRole('button', { name: /^#16 / })).toHaveCount(0);
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveText('Initialize the board');

  // An answer shows at once: the request is gone and the card is idle.
  await expect(answerButton(page)).toBeVisible();
  await sendAnswer(page, 12, { choice: 'Keep compatibility (recommended)', text: 'Keep the current name.' });
  await closeMessages(page);
  await expect(answerButton(page)).toHaveCount(0, { timeout: 2_000 });
  await expect(lane(page, 'Doing').getByRole('button', { name: /^#12 AI Paused / })).toBeVisible({ timeout: 2_000 });

  // A change made here shows at once, with a dialog open: the preview makes the card a draft at the
  // first change, and the card is a draft on its tile.
  await task(page, 14).click();
  await details(page).getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const preview = page.getByRole('dialog', { name: /^#14 / });
  await preview.getByRole('textbox', { name: 'Title', exact: true }).fill('Changed in the preview');
  // The dialog hides the board from the accessibility tree, so the tile is found by its text.
  const tile = page.getByRole('button', { name: /^#14(?!\d)/, includeHidden: true });
  await expect(tile.getByText('Draft', { exact: true })).toHaveCount(1, { timeout: 2_000 });

  // Discarding takes the draft back.
  await preview.getByRole('button', { name: 'Cancel', exact: true }).click();
  await page.getByRole('button', { name: 'Discard and close' }).click();
  await expect(preview).toHaveCount(0);
  await expect(task(page, 14).getByText('Draft', { exact: true })).toHaveCount(0, { timeout: 2_000 });

  // A change from the CLI made while a dialog is open waits until it has been closed for 3 seconds. The Ask AI
  // dialog closes without sending, so nothing reads the board at once.
  // A second page with no dialog open watches the same board: once its stream shows the change, the stream has told
  // this page of it too, while the dialog is open here.
  const watcher = await context.newPage();
  await watcher.goto(page.url());
  await waitForSync(watcher);
  await expect(lane(watcher, 'Doing').getByRole('button', { name: /^#15 / })).toHaveCount(0);
  await page.bringToFront();
  const create = await openAskAi(page);
  cliOk(mainProject, ['mv', '15', 'doing']);
  await expect(lane(watcher, 'Doing').getByRole('button', { name: /^#15 / })).toBeVisible();
  await watcher.close();
  await expect(lane(page, 'Doing').getByRole('button', { name: /^#15 /, includeHidden: true })).toHaveCount(0);
  await create.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(create).toHaveCount(0);
  await expect(lane(page, 'Doing').getByRole('button', { name: /^#15 / })).toHaveCount(0);
  // After the wait it is shown, with no reload.
  await expect(lane(page, 'Doing').getByRole('button', { name: /^#15 / })).toBeVisible({ timeout: 5_000 });
});

/** A document near the 50,000-character limit with GFM, lists, code, Mermaid and an image. */
function bigDocument(origin: string): string {
  const head = [
    'Intro paragraph of the long document.',
    '',
    `![sample picture](${origin}/ok.png)`,
    '',
    '```mermaid',
    'flowchart TD',
    '  Start --> Finish',
    '```',
    '',
  ].join('\n');
  const section = (n: number) =>
    `## Section ${n}\n\nText ${n}.\n\n- a${n}\n- b${n}\n\n| x | y |\n|---|---|\n| ${n} | ${n} |\n\n\`\`\`\ncode ${n}\n\`\`\`\n\n`;
  let text = head;
  let n = 1;
  while (text.length + section(n).length < 49_900) text += section(n++);
  return `${text}Last line of the document.`;
}

test('a 50,000-character document is shown with a bounded page, and is edited and saved as before', async ({ page }) => {
  // The heaviest test of the suite: two pages hold the whole document. It takes 30 to 40 seconds on a CI runner, close to the default limit.
  test.slow();
  const id = nextTaskId(mainProject);
  const file = path.join(work, 'big.md');
  const text = bigDocument(images.origin);
  expect(text.length).toBeGreaterThan(49_000);
  expect(text.length).toBeLessThanOrEqual(50_000);
  writeFileSync(file, text);
  // The document is close to the limit, so the card is a person's, which needs no condition in its front matter.
  cliOk(mainProject, ['add', 'Big document', '--desc-file', file, '--assignee', 'human']);
  await readBoardAfterReset(page);

  await task(page, id).click();
  const panel = details(page).getByRole('tabpanel');
  await expect(panel.getByText('Intro paragraph of the long document.')).toBeVisible();
  await expect(panel.getByRole('img', { name: 'sample picture' })).toBeVisible();
  await expect.poll(() => panel.getByRole('img', { name: 'sample picture' }).evaluate((img) => (img as HTMLImageElement).naturalWidth)).toBeGreaterThan(0);
  // The diagram near the top is drawn.
  await expect(panel.locator('.md-mermaid__svg svg').first()).toBeVisible({ timeout: 20_000 });
  await expect(panel.getByRole('heading', { name: 'Section 1', exact: true })).toBeVisible();
  await expect(panel.getByRole('table').first()).toBeVisible();

  // Only the blocks near the viewport are in the page: the drawer stays small, and the end is not there yet.
  const nodes = await details(page).evaluate((element) => element.querySelectorAll('*').length);
  expect(nodes).toBeLessThan(3_000);
  await expect(panel.getByText('Last line of the document.')).toHaveCount(0);
  // Scrolling to the end brings the end in.
  await panel.evaluate((element) => {
    element.scrollTop = element.scrollHeight;
  });
  await expect(panel.getByText('Last line of the document.')).toBeVisible({ timeout: 20_000 });

  // Edit and save: the dialog opens from the whole text, and a later save wins over an earlier one.
  await putDraft(id);
  await details(page).getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: new RegExp(`^#${id} Task preview`) });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByText(new RegExp(`^${text.length.toLocaleString('en-US')} / 50,000`))).toBeVisible({ timeout: 30_000 });

  // A second page saves a title first.
  const second = await page.context().newPage();
  await second.goto('/');
  await waitForSync(second);
  await task(second, id).click();
  await details(second).getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const secondDialog = second.getByRole('dialog', { name: new RegExp(`^#${id} Task preview`) });
  await secondDialog.getByRole('textbox', { name: 'Title', exact: true }).fill('Saved from the second page');
  await secondDialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(secondDialog).toHaveCount(0);
  await expect.poll(() => JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task.title).toBe('Saved from the second page');
  await second.close();

  // The first page saves later, from what it opened with: its title is the one that stays, and the text is kept whole.
  await dialog.getByRole('textbox', { name: 'Title', exact: true }).fill('Saved from the first page');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0, { timeout: 30_000 });
  await expect.poll(() => JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task.title).toBe('Saved from the first page');
  const stored = JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task;
  expect(stored.body.trim()).toBe(text.trim());
  expect(stored.draft).toBe('human');
});
