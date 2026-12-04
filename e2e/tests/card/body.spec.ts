import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { expectHistoryNote } from '../../helpers/history';
import { expect, test as base, type Locator, type Page } from '../../helpers/fixtures';
import { cli, cliOk, mainProject, resetBoard, taskBody, workspace, type TaskJson } from '../../helpers/cli';
import { putDraft } from '../../helpers/drafts';
import { waitForSync } from '../../helpers/ui';

// The task body on the real page: its sections, pictures and diagram, a card that is Done and still takes a
// person's edit, and the edit dialog that saves once and rewrites nothing unless asked.

interface ShownTask extends TaskJson {
  description: string;
  draft: 'human' | 'ai' | null;
  history: { at: string; reason: string }[];
}

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });
const body = (dialog: Locator) => dialog.getByRole('textbox', { name: 'Description (Markdown)' });

function show(id: number): ShownTask {
  return JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task;
}

async function openBoard(page: Page): Promise<void> {
  await page.goto('/');
  await waitForSync(page);
}

const png = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgaPj/HwAEggJ/59habAAAAABJRU5ErkJggg==',
  'base64',
);

// Every test has a folder of its own for the files it writes, removed when it ends.
const test = base.extend<{ work: string }>({
  work: async ({}, use) => {
    const dir = mkdtempSync(path.join(os.tmpdir(), 'agent-board-e2e-body-'));
    await use(dir);
    rmSync(dir, { recursive: true, force: true });
  },
});

test.beforeEach(() => {
  resetBoard(mainProject);
});

/** Writes a body to a file for `--desc-file` and returns its path. */
function writeBody(work: string, text: string): string {
  const file = path.join(work, `body-${Math.random().toString(16).slice(2)}.md`);
  writeFileSync(file, text);
  return file;
}

test('a task body shows its sections, consecutive captures side by side, and a Mermaid diagram that enlarges', async ({ page, work }) => {
  const one = path.join(work, 'one.png');
  const two = path.join(work, 'two.png');
  writeFileSync(one, png);
  writeFileSync(two, png);
  const first = JSON.parse(cliOk(mainProject, ['attachment', 'add', '13', '--file', one, '--actor', 'ai', '--json']).stdout);
  const second = JSON.parse(cliOk(mainProject, ['attachment', 'add', '13', '--file', two, '--actor', 'ai', '--json']).stdout);
  const ids = [first, second].map((item) => (item.attachment?.id ?? item.id) as string);
  const markdown = [
    '## Work',
    '',
    `![one](attachment:${ids[0]})`,
    `![two](attachment:${ids[1]})`,
    '',
    '```mermaid',
    'graph TD; A-->B;',
    '```',
    '',
  ].join('\n');
  cliOk(mainProject, ['edit', '13', '--desc-file', writeBody(work, markdown)]);

  await openBoard(page);
  await task(page, 13).click();
  const panel = details(page);
  // The body is written as numbered chapters; the captures sit in one group, side by side.
  await expect(panel.getByRole('heading', { name: 'Work', level: 3 })).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Enlarge one' })).toBeVisible();
  await expect(panel.getByRole('button', { name: 'Enlarge two' })).toBeVisible();
  await expect
    .poll(() => panel.getByRole('img', { name: 'one' }).evaluate((img) => (img as HTMLImageElement).naturalWidth))
    .toBe(1);

  // A capture enlarges on a press and closes with Escape.
  await panel.getByRole('button', { name: 'Enlarge one' }).click();
  await expect(page.getByRole('dialog')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  // The Mermaid diagram draws as a figure and enlarges on a press.
  const diagram = panel.locator('figure.md-mermaid');
  await expect(diagram).toBeVisible();
  await expect(diagram.locator('svg')).toHaveCount(1);
  await diagram.getByRole('button', { name: 'Enlarge diagram' }).click();
  await expect(page.locator('.lightbox__diagram')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('.lightbox__diagram')).toHaveCount(0);
});


test('a Done task rejects agent edits while a person can still edit and show its body', async ({ page, work }) => {
  await openBoard(page);
  // The agent reports the work: the card stays in Doing, paused.
  cliOk(mainProject, ['state', '13', 'running', '--actor', 'ai', '--reason', 'Working.']);
  cliOk(mainProject, ['state', '13', 'paused', '--actor', 'ai', '--reason', 'Reported as finished.']);
  expect(show(13)).toMatchObject({ taskStatus: 'doing', agentStatus: 'paused' });
  await expect(page.getByRole('region', { name: 'Doing' }).getByRole('button', { name: /^#13(?!\d)/ })).toBeVisible();

  // The coordinator moves it to Done with a reason.
  cliOk(mainProject, ['mv', '13', 'done', '--actor', 'human', '--reason', 'Accepted.']);
  await expect(page.getByRole('region', { name: 'Done' }).getByRole('button', { name: /^#13(?!\d)/ })).toBeVisible();

  // Done is read-only for agents. A human can still edit it in the page below.
  const refused = cli(mainProject, ['edit', '13', '--desc-file', writeBody(work, taskBody('Corrected after Done.'))]);
  expect(refused.code).not.toBe(0);
  expect(refused.stderr).toContain('task #13 is done and read-only for agents');
  expect(show(13)).toMatchObject({ taskStatus: 'done', agentStatus: 'idle' });
  await task(page, 13).click();
  await expect(details(page)).toContainText('Check the layout at 1280, 800, and 480 px.');
  await expect(details(page)).toContainText('Done');

  // Human editing in the page remains available: make a draft, edit the body, and save it while Done.
  await putDraft(13);
  await details(page).getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: /^#13 / });
  await expect(body(dialog).getByText('Check the layout at 1280, 800, and 480 px.')).toBeVisible();
  await body(dialog).getByText('Check the layout at 1280, 800, and 480 px.').click();
  await page.keyboard.press('End');
  await page.keyboard.type(' Second line after Done.');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(show(13)).toMatchObject({ taskStatus: 'done', draft: 'human' });
  expect(show(13).description).toContain('Second line after Done.');
});

test('the edit dialog writes nothing when it is opened and closed unchanged, and saves its text and pictures once when changed', async ({ page, work }) => {
  const picture = path.join(work, 'keep.png');
  writeFileSync(picture, png);
  const added = JSON.parse(cliOk(mainProject, ['attachment', 'add', '15', '--file', picture, '--actor', 'ai', '--json']).stdout);
  const pictureId = (added.attachment?.id ?? added.id) as string;
  cliOk(mainProject, ['edit', '15', '--desc-file', writeBody(work, `## Work\n\nIntro text.\n\n![kept](attachment:${pictureId})\n`)]);

  const file = path.join(workspace(mainProject).folder, 'tasks', '15', 'TASK.md');

  await openBoard(page);
  await task(page, 15).click();
  await putDraft(15);
  await expect.poll(() => show(15).draft).toBe('human');
  expectHistoryNote(show(15).history.at(-1), ['Marked task as draft.']);
  expect(readFileSync(file, 'utf8')).toContain('reason: Marked task as draft.');
  const before = readFileSync(file, 'utf8');
  const beforeTime = statSync(file).mtimeMs;
  await details(page).getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: /^#15 / });
  await expect(body(dialog).getByText('Intro text.')).toBeVisible();
  // Opened and closed with no change: the file is not written, and its time does not move.
  await dialog.getByRole('button', { name: 'Close', exact: true }).first().click();
  await expect(dialog).toHaveCount(0);
  expect(readFileSync(file, 'utf8')).toBe(before);
  expect(statSync(file).mtimeMs).toBe(beforeTime);

  // Opened again, changed, and saved: the text is written once, and the picture's reference stays.
  await details(page).getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const again = page.getByRole('dialog', { name: /^#15 / });
  await expect(body(again).getByText('Intro text.')).toBeVisible();
  await body(again).getByText('Intro text.').click();
  await page.keyboard.press('End');
  await page.keyboard.type(' Added line.');
  await expect(again.getByText('You have unsaved changes.')).toBeVisible();
  await again.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(again).toHaveCount(0);
  const stored = show(15);
  expect(stored.description).toContain('Intro text. Added line.');
  expect(stored.description).toContain(`attachment:${pictureId}`);
});
