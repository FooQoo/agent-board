import { readFileSync } from 'node:fs';
import path from 'node:path';
import {
  cli,
  cliCatalogOk,
  cliOk,
  connectFixtureAgent,
  defaultAcceptanceBody,
  replaceFileAtomically,
  replaceTaskBodyPreservingFrontmatter,
  workspace,
} from '../../helpers/cli';
import { putDraft } from '../../helpers/drafts';
import { expect, test as base, type Page } from '../../helpers/own-serve';
import { readTaskRecord } from '../../helpers/project-row';
import { waitForSync } from '../../helpers/ui';

// The history of a card on the real page: it is kept in TASK.md, survives a restart of the server, shows what was
// written there, and stays whole when a body edit and a lane change cross. Every test has a data area and a serve of
// its own (helpers/own-serve.ts) with one project in it.

const PROJECT = 'History E2E';

interface Context {
  home: string;
  pid: string;
  /** `agboard --project <this project> <args>`, which must succeed; returns its output. */
  run: (args: string[]) => string;
  addTask: (title: string, description?: string) => number;
  taskFile: (id: number) => string;
  show: (id: number) => TaskView;
}

interface TaskView {
  id: number;
  taskStatus: string;
  draft: 'human' | 'ai' | null;
  body: string;
  acceptance: { id: string; text: string; done: boolean }[];
  history: { at: string; reason: string }[];
}

const test = base.extend<{ project: Context }>({
  project: async ({ ownServe }, use) => {
    const home = ownServe.home;
    const created = cliCatalogOk(['project', 'create', PROJECT, '--json'], home);
    const pid = (JSON.parse(created.stdout) as { project: { id: string } }).project.id;
    const run = (args: string[]) => cliOk(PROJECT, args, home).stdout;
    const show = (id: number) => (JSON.parse(run(['show', String(id), '--json'])) as { task: TaskView }).task;
    const addTask = (title: string, description = 'History body.') => {
      const body = description.startsWith('---') ? description : `${defaultAcceptanceBody}${description}`;
      const result = JSON.parse(run(['add', title, `--desc=${body}`, '--assignee', 'ai', '--actor', 'human', '--json'])) as { task: { id: number } };
      connectFixtureAgent(home, PROJECT);
      return result.task.id;
    };
    const taskFile = (id: number) => path.join(workspace(PROJECT, home).folder, 'tasks', String(id), 'TASK.md');
    // The serve notices a project made after it started from its file watcher; wait until it lists it.
    await expect
      .poll(async () => (await (await fetch(`${ownServe.url}api/projects`)).text()).includes(pid))
      .toBe(true);
    await use({ home, pid, run, addTask, taskFile, show });
  },
});

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const card = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

async function open(page: Page, pid: string): Promise<void> {
  await page.goto(`/?project=${pid}`);
  await waitForSync(page);
}

test('a new task keeps its history in TASK.md, and the details show it again after the server restarts', async ({ page, project, ownServe }) => {
  const id = project.addTask('History after restart');
  project.run(['mv', String(id), 'doing', '--actor', 'human', '--reason', 'Start the real task']);
  const task = project.show(id);
  expect(task.history).toHaveLength(2);
  for (const event of task.history) expect(Object.keys(event).sort()).toEqual(['at', 'reason']);
  expect(task.history.at(-1)).toMatchObject({ reason: 'Start the real task' });
  const folder = path.dirname(path.dirname(path.dirname(project.taskFile(id))));
  const metadata = JSON.parse(readTaskRecord(folder, id) ?? '{}') as Record<string, unknown>;
  expect(metadata).toMatchObject({ formatVersion: 3, taskStatus: 'doing' });
  expect(metadata).not.toHaveProperty('history');
  expect(readFileSync(project.taskFile(id), 'utf8')).toContain('history:');

  await ownServe.restart();
  await open(page, project.pid);
  await card(page, id).click();
  await details(page).getByRole('tab', { name: /^History/ }).click();
  await expect(details(page).getByRole('tabpanel')).toContainText('Start the real task');
  expect(project.show(id).history).toHaveLength(2);
});

test('saving a body edit after a concurrent lane change keeps the newest event, and a CLI replacement keeps the history', async ({ page, project }) => {
  const id = project.addTask('Concurrent edit history', '## Work\n\nOriginal body.');
  await open(page, project.pid);
  await card(page, id).click();
  const panel = details(page);
  await putDraft(id, true, { origin: new URL(page.url()).origin, project: PROJECT, home: project.home });
  await panel.getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: new RegExp(`^#${id} Task preview`) });
  const editor = dialog.getByRole('textbox', { name: 'Description (Markdown)' });
  await expect(editor.getByText('Original body.')).toBeVisible();
  await editor.getByText('Original body.').click();
  await page.keyboard.press('End');
  await page.keyboard.type('\nSaved after status update.');
  const moved = await page.evaluate(
    async ({ taskId, projectId }) => {
      const token = document.querySelector('meta[name="agboard-token"]')?.getAttribute('content') ?? '';
      const response = await fetch(`/api/projects/${projectId}/tasks/${taskId}/move`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'X-Agboard-Token': token },
        body: JSON.stringify({ taskStatus: 'doing', reason: 'Concurrent lane update' }),
      });
      return response.status;
    },
    { taskId: id, projectId: project.pid },
  );
  expect(moved).toBe(200);
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect.poll(() => project.show(id).body).toContain('Saved after status update.');
  let task = project.show(id);
  expect(task.taskStatus).toBe('doing');
  expect(task.history.at(-1)).toMatchObject({ reason: 'Concurrent lane update' });
  expect(task.history.filter((event) => event.reason === 'Concurrent lane update')).toHaveLength(1);
  await panel.getByRole('button', { name: 'Finalize', exact: true }).click();
  // The CLI refuses a draft, so wait until the finalized task is saved.
  await expect.poll(() => project.show(id).draft).toBeNull();

  const replacement = path.join(project.home, 'replacement.md');
  replaceFileAtomically(replacement, '## Work\n\nCLI replacement without a history field.\n');
  project.run(['edit', String(id), '--desc-file', replacement]);
  task = project.show(id);
  expect(task.body).toContain('CLI replacement without a history field.');
  expect(task.history.some((event) => event.reason === 'Concurrent lane update')).toBe(true);
  expect(task.history.at(-1)?.reason).toContain('draft');
  expect(readFileSync(project.taskFile(id), 'utf8')).toContain('Concurrent lane update');
});

test('history notes written with the CLI show in the details, newest first, and do not change the lane time', async ({ page, project }) => {
  const id = project.addTask('AI work notes');
  const initial = project.show(id);
  project.run(['history', 'add', String(id), '--reason', 'AI checked the implementation.\nAll targeted tests passed.']);
  const reasonFile = path.join(project.home, 'work-note.txt');
  replaceFileAtomically(reasonFile, 'Verified persistence after restart.');
  project.run(['history', 'add', String(id), '--reason-file', reasonFile]);
  expect(project.show(id).history.at(-1)?.reason).toBe('Verified persistence after restart.');

  await open(page, project.pid);
  await card(page, id).click();
  await details(page).getByRole('tab', { name: /^History/ }).click();
  const rows = details(page).getByRole('tabpanel').getByRole('listitem');
  await expect(rows).toHaveCount(3);
  await expect(rows.first()).toContainText('Verified persistence after restart.');
  await expect(details(page).getByRole('tabpanel')).toContainText('All targeted tests passed.');
  expect(project.show(id).history.slice(0, initial.history.length)).toEqual(initial.history);
});

test('a direct edit of TASK.md shows in the details, and a history the product cannot read is shown as a problem and is not written over', async ({ page, project }) => {
  const id = project.addTask('Direct history edits', 'Before external edit.');
  await open(page, project.pid);
  replaceTaskBodyPreservingFrontmatter(project.taskFile(id), 'After external edit.');
  await expect.poll(() => project.show(id).body).toContain('After external edit.');
  await expect(async () => {
    await page.reload();
    await waitForSync(page);
    await card(page, id).click();
    await expect(details(page).getByRole('tabpanel')).toContainText('After external edit.', { timeout: 2_000 });
  }).toPass({ timeout: 20_000 });

  const invalid = `---\nacceptance:\n  - id: AC-1\n    text: Valid acceptance remains readable\n    done: false\nhistory: null\n---\n\nBody with invalid history.`;
  replaceFileAtomically(project.taskFile(id), invalid);
  const snapshot = () => JSON.parse(project.run(['snapshot', '--json'])) as { problems: { file: string }[] };
  await expect.poll(() => snapshot().problems.some((problem) => problem.file.endsWith(`tasks/${id}/TASK.md`))).toBe(true);
  const beforeRejectedWrite = readFileSync(project.taskFile(id), 'utf8');
  const refused = cli(PROJECT, ['mv', String(id), 'doing', '--actor', 'human', '--reason', 'Must be refused'], project.home);
  expect(refused.code).not.toBe(0);
  expect(readFileSync(project.taskFile(id), 'utf8')).toBe(beforeRejectedWrite);
});
