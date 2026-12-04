import os from 'node:os';
import path from 'node:path';
import { cliOk, mainProject, projectId, replaceFileAtomically, resetBoard, type TaskJson } from '../../helpers/cli';
import { expect, test, type Locator, type Page } from '../../helpers/fixtures';
import { editorValue, pasteMarkdown, waitForSync } from '../../helpers/ui';

// The epic dialog on the real page: its name, colour, document, tasks, and images are saved together; a task opened from
// the list asks first when the epic has unsaved changes. The seed's card #14 is put into the epic before each test.

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

function epicOf(id: string): { id: string; name: string; color: string; document: string } {
  return JSON.parse(cliOk(mainProject, ['epic', 'show', id, '--json']).stdout).epic;
}

function taskOf(id: number): TaskJson & { epicId: string | null } {
  return JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task;
}

/** The document body as a person pastes it into the body editor: free Markdown, no frontmatter. */
const DOCUMENT = [
  '## Goal',
  '',
  'Share files between the tasks of one epic.',
  '',
  '## Scope',
  '',
  'The shared folder only.',
  '',
  '## Approach',
  '',
  'Write the document first, then the tasks.',
  '',
].join('\n');

async function openEpic(page: Page, epicId: string): Promise<Locator> {
  // The epic label on a card is a data attribute; it has no accessible name of its own.
  await page.locator(`[data-epic-label="${epicId}"]`).first().click();
  const dialog = page.getByRole('dialog').filter({ has: page.getByRole('textbox', { name: 'Title' }) });
  await expect(dialog).toBeVisible();
  return dialog;
}

/** Put the seed back, make the epic FILE-SHARE with card #14 in it, and open the board. */
async function openBoard(page: Page): Promise<void> {
  resetBoard(mainProject);
  cliOk(mainProject, ['epic', 'add', 'FILE-SHARE', '--name', 'File share', '--color', '#7C3AED', '--actor', 'human']);
  cliOk(mainProject, ['edit', '14', '--epic', 'FILE-SHARE']);
  await page.goto(`/?project=${projectId(mainProject)}`);
  await waitForSync(page);
  await expect(page.locator('[data-epic-label="FILE-SHARE"]').first()).toBeVisible();
}

test('the epic dialog saves its name, colour, and document together, and its contents are read back by the CLI', async ({ page }) => {
  await openBoard(page);
  const dialog = await openEpic(page, 'FILE-SHARE');

  // Name, colour, and document; nothing is stored until Save.
  await dialog.getByRole('textbox', { name: 'Title' }).fill('File sharing');
  await dialog.getByRole('button', { name: 'Choose a label color' }).click();
  await page.getByLabel('HEX', { exact: true }).fill('#2563eb');
  await page.getByLabel('HEX', { exact: true }).press('Escape');
  await pasteMarkdown(dialog.getByRole('textbox', { name: 'Epic details (Markdown)' }), DOCUMENT);
  expect(epicOf('FILE-SHARE').name).toBe('File share');
  await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeEnabled();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);

  // The CLI reads the same epic: the name, the colour, and the document.
  await expect.poll(() => epicOf('FILE-SHARE').name).toBe('File sharing');
  const stored = epicOf('FILE-SHARE');
  expect(stored.color).toBe('#2563EB');
  expect(stored.document).toContain('## Approach');
  expect(stored.document).not.toContain('acceptance:');
  expect(taskOf(14).epicId).toBe('FILE-SHARE');

  // The label shows the new colour.
  await expect(page.locator('[data-epic-label="FILE-SHARE"]').first()).toHaveCSS('background-color', 'rgb(37, 99, 235)');
  await expect(task(page, 14).locator('[data-epic-label="FILE-SHARE"]')).toHaveCount(1);
});

test('a task opened from the progress table asks first when the epic has unsaved changes; going back keeps the edit, and moving discards it', async ({ page }) => {
  await openBoard(page);
  const dialog = await openEpic(page, 'FILE-SHARE');
  await dialog.getByRole('textbox', { name: 'Title' }).fill('Unsaved name');

  // The task name in the list asks before the dialog closes.
  await dialog.getByRole('button', { name: 'Prepare the Windows build', exact: true }).click();
  const ask = page.getByRole('dialog', { name: /Discard changes\?/ });
  await expect(ask.getByText('You have unsaved changes. If you close now, what you entered will be lost.')).toBeVisible();
  // Back returns to the epic with the text kept.
  await ask.getByRole('button', { name: 'Back', exact: true }).click();
  await expect(ask).toHaveCount(0);
  await expect(dialog.getByRole('textbox', { name: 'Title' })).toHaveValue('Unsaved name');

  // Moving discards the epic's change and shows the task.
  await dialog.getByRole('button', { name: 'Prepare the Windows build', exact: true }).click();
  await page.getByRole('dialog', { name: /Discard changes\?/ }).getByRole('button', { name: 'Discard and move', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveText('Prepare the Windows build');
  expect(epicOf('FILE-SHARE').name).toBe('File share');
});

test('epic reference conditions stay in the Markdown body, with no conditions section in the dialog', async ({ page }) => {
  await openBoard(page);
  const plan = path.join(os.tmpdir(), `epic-plan-${process.pid}-${Date.now()}.md`);
  const text = '## Goal\n\nGoal.\n\n## Reference conditions\n\n- [x] Planned\n- [ ] Open\n';
  replaceFileAtomically(plan, text);
  cliOk(mainProject, ['epic', 'edit', 'FILE-SHARE', '--document-file', plan]);
  const stored = JSON.parse(cliOk(mainProject, ['epic', 'show', 'FILE-SHARE', '--json']).stdout).epic;
  expect(stored).not.toHaveProperty('acceptance');
  expect(stored.body).toBe(text.trimEnd());
  await page.reload();
  await waitForSync(page);
  const dialog = await openEpic(page, 'FILE-SHARE');
  await expect(dialog.getByRole('button', { name: /^Acceptance conditions/ })).toHaveCount(0);
  await expect.poll(() => editorValue(dialog.getByRole('textbox', { name: 'Epic details (Markdown)' }))).toContain('Planned');
});
