import { cli, cliOk, defaultAcceptanceBody, mainProject, nextTaskId, resetBoard, taskBody } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { openHeaderItem, readBoardAfterReset, waitForSync } from '../../helpers/ui';

// The preview dialog of an epic on the real page and the real server: it opens from the task's epic tab and from the
// epic's details, the first change makes a draft the CLI refuses, and a discard and a save are taken by the server.

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });
const BODY = defaultAcceptanceBody + taskBody('## Work\n\nOriginal text.\n\n## Notes\n\nKept.');

test.beforeEach(() => {
  resetBoard(mainProject);
});

async function openBoard(page: Page): Promise<void> {
  await page.goto('/');
  await waitForSync(page);
  await readBoardAfterReset(page);
}

test('the epic tab and the epic details open the epic preview; a draft epic is refused by the CLI, discarded and saved on the server', async ({
  page,
}) => {
  cliOk(mainProject, ['epic', 'add', 'PREVIEWEP', '--name', 'Preview epic', '--color', '#7C3AED', '--actor', 'human']);
  const id = nextTaskId(mainProject);
  cliOk(mainProject, ['add', 'In the preview epic', `--desc=${BODY}`, '--assignee', 'ai', '--actor', 'human', '--epic', 'PREVIEWEP']);
  await openBoard(page);
  const epic = () => JSON.parse(cliOk(mainProject, ['epic', 'show', 'PREVIEWEP', '--json']).stdout).epic as {
    name: string;
    draft: 'human' | 'ai' | null;
  };
  const epicDialog = page.getByRole('dialog', { name: /Epic preview/ });

  // From the task's epic tab: the heading under the title, with Open full screen.
  await task(page, id).click();
  await details(page).getByRole('tab', { name: /^Epic/ }).click();
  await expect(details(page).getByRole('heading', { name: 'Preview epic', exact: true })).toBeVisible();
  await details(page).getByRole('button', { name: 'Open full screen (epic)' }).click();
  await expect(epicDialog).toBeVisible();
  await expect(epicDialog.getByRole('textbox', { name: 'Title', exact: true })).toHaveValue('Preview epic');
  await expect(epicDialog.getByRole('button', { name: 'Save', exact: true })).toBeDisabled();
  expect(epic().draft).toBeNull();
  await epicDialog.getByRole('button', { name: 'Close', exact: true }).first().click();
  await expect(epicDialog).toHaveCount(0);

  // From the epic details: the pencil.
  await page.getByRole('button', { name: 'Close details' }).click();
  await openHeaderItem(page, 'Epics');
  await page.getByRole('list', { name: 'Epics in this project' }).getByRole('listitem').filter({ hasText: 'Preview epic' }).getByRole('button').first().click();
  await page.getByRole('button', { name: 'Edit epic' }).click();
  await expect(epicDialog).toBeVisible();
  const name = epicDialog.getByRole('textbox', { name: 'Title', exact: true });

  // The first change makes a draft, and the CLI is refused.
  await name.fill('Preview epic, changed');
  await expect.poll(() => epic().draft).toBe('human');
  const refused = cli(mainProject, ['epic', 'edit', 'PREVIEWEP', '--name', 'By an agent', '--json']);
  expect(refused.code).toBe(1);
  expect(JSON.parse(refused.stderr || refused.stdout).error.code).toBe('epic_is_draft');
  expect(epic().name).toBe('Preview epic');

  // The discard question stays on top of the editor: the keys do not save under it.
  await epicDialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await page.keyboard.press('Control+s');
  await expect(page.getByRole('button', { name: 'Discard and close' })).toBeVisible();
  await page.getByRole('button', { name: 'Keep editing' }).click();
  expect(epic().name).toBe('Preview epic');

  // Discarding on the real server gives the epic back unchanged.
  await epicDialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await page.getByRole('button', { name: 'Discard and close' }).click();
  await expect(epicDialog).toHaveCount(0);
  await expect.poll(() => epic().draft).toBeNull();
  expect(epic().name).toBe('Preview epic');
  expect(cli(mainProject, ['epic', 'edit', 'PREVIEWEP', '--name', 'Preview epic']).code).toBe(0);

  // Saving on the real server stores the change and gives the epic back.
  await page.getByRole('button', { name: 'Edit epic' }).click();
  await expect(epicDialog).toBeVisible();
  await name.fill('Preview epic, saved');
  await expect.poll(() => epic().draft).toBe('human');
  await epicDialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(epicDialog).toHaveCount(0);
  await expect.poll(() => epic().name).toBe('Preview epic, saved');
  expect(epic().draft).toBeNull();

  // Cmd+S and Ctrl+S save an epic as the Save button does.
  for (const [keys, text] of [['Meta+s', 'Saved with Cmd+S'], ['Control+s', 'Saved with Ctrl+S']]) {
    await page.getByRole('button', { name: 'Edit epic' }).click();
    await expect(epicDialog).toBeVisible();
    await name.fill(text);
    await expect(epicDialog.getByRole('button', { name: 'Save', exact: true })).toBeEnabled();
    await page.keyboard.press(keys);
    await expect(epicDialog).toHaveCount(0);
    await expect.poll(() => epic().name).toBe(text);
    expect(epic().draft).toBeNull();
  }
});
