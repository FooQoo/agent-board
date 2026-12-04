import { expect, test, type Locator, type Page } from '../helpers/fixtures';
import { cliOk, listTasks, mainProject, nextTaskId, resetBoard, taskBody, type TaskJson } from '../helpers/cli';
import { putDraft } from '../helpers/drafts';
import { editorValue, readBoardAfterReset, waitForSync, waitUntilStable } from '../helpers/ui';

// The whole path of a draft on the real page: make a card a draft, edit its body in the rich editor, save it, and
// hand it back. The CLI shows what was stored. A body keeps the three required headings; edits add text at its end.

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

interface ShownTask extends TaskJson {
  description: string;
  body: string;
  draft: 'human' | 'ai' | null;
}

function show(id: number): ShownTask {
  return JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task;
}

/** The labels the run button beside the agent can have. */
const RUN_BUTTON_LABELS = new Set(['Execution log', 'Run now', 'Run epic', 'Loading…']);

/** The names of the toolbar buttons beside the tabs, left to right, without the agent picker and the run button. */
function toolbarLabels(page: Page): Promise<string[]> {
  return details(page)
    .getByRole('toolbar', { name: 'Task actions' })
    .getByRole('button')
    .evaluateAll((buttons) => buttons.map((button) => button.getAttribute('aria-label') ?? button.textContent ?? ''))
    .then((labels) => labels.filter((label) => !RUN_BUTTON_LABELS.has(label.trim()) && !label.startsWith('Change agent')));
}

/** The body the card starts with: the required headings and one line of text. */
const SEED = taskBody('## Work\n\nOld text.\n\n## Notes\n\nKept.');

let id: number;

test.beforeEach(async ({ page }) => {
  resetBoard(mainProject);
  id = nextTaskId(mainProject);
  cliOk(mainProject, ['add', 'Draft me', `--desc=${SEED}`]);
  await page.goto('/');
  await waitForSync(page);
  await readBoardAfterReset(page);
  await task(page, id).click();
});

/** Starts from a draft: there is no button for it, so the server is asked and the page reads the card again. */
async function startFromDraft(page: Page): Promise<void> {
  await putDraft(id);
  await expect.poll(() => show(id).draft).toBe('human');
  await page.goto('/');
  await waitForSync(page);
  await task(page, id).click();
  await expect(details(page).getByRole('region', { name: 'Draft' })).toBeVisible();
}

async function openEditor(page: Page): Promise<{ dialog: Locator; editor: Locator }> {
  await details(page).getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: new RegExp(`^#${id} Task preview`) });
  await expect(dialog).toBeVisible();
  const editor = dialog.getByRole('textbox', { name: 'Description (Markdown)' });
  // The rich editor loads its text after the dialog opens; typing before that is lost.
  await expect(editor.getByText('Old text.')).toBeVisible();
  return { dialog, editor };
}

/** Put the caret at the end of the seeded text line and type, as a person would. */
async function typeAtEnd(page: Page, editor: Locator, text: string): Promise<void> {
  await editor.getByText('Old text.').click();
  await page.keyboard.press('End');
  await page.keyboard.type(text);
}

test('a task becomes a draft, is edited and saved, and finalized from the details', async ({ page }) => {
  // Before: an ordinary card offers Preview, and no Make draft.
  expect(await toolbarLabels(page)).toEqual(['Open full screen (task)', 'Archive task']);
  await expect(details(page).getByRole('button', { name: 'Make draft' })).toHaveCount(0);
  await startFromDraft(page);

  // The draft is marked on the tile and in the details; the toolbar is the same, with Archive at the right end.
  await expect(task(page, id).getByText('Draft', { exact: true })).toHaveCount(1);
  const banner = details(page).getByRole('region', { name: 'Draft' });
  await expect(banner).toContainText('Agents can only read this task. Once you finalize it, agents can work on it.');
  expect(await toolbarLabels(page)).toEqual(['Open full screen (task)', 'Archive task']);
  await expect(details(page).getByRole('button', { name: 'Make draft' })).toHaveCount(0);

  const { dialog, editor } = await openEditor(page);
  await expect(dialog).toContainText('Task preview');
  // The dialog opens with the current text, nothing changed yet, and Save disabled.
  expect(await editorValue(editor)).toContain('## Work\n\nOld text.');
  await expect(dialog.getByText('You have unsaved changes.')).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeDisabled();
  await expect(dialog.getByText(`${SEED.length} / 50,000`)).toBeVisible();

  await dialog.getByRole('textbox', { name: 'Title', exact: true }).fill('Draft me, rewritten');
  await typeAtEnd(page, editor, 'Plan line.');
  expect(await editorValue(editor)).toContain('Plan line.');
  await expect(dialog.getByText('You have unsaved changes.')).toBeVisible();

  // The outline lists the three required headings, and an entry takes the caret to its heading.
  const outline = dialog.getByRole('navigation', { name: 'Outline' });
  await expect(outline.getByRole('button')).toHaveText(['01Work', '02Notes']);
  await outline.getByRole('button', { name: /Notes$/ }).click();
  await expect(editor).toBeFocused();
  await expect
    .poll(() =>
      page.evaluate(() => {
        const node = window.getSelection()?.anchorNode;
        const element = node instanceof Element ? node : node?.parentElement;
        return element?.closest('h2')?.textContent ?? null;
      }),
    )
    .toBe('Notes');

  // Nothing is stored until it is saved.
  expect(show(id).body).toBe(SEED);

  // Saving keeps the card a draft: the dialog has no draft box, and finalizing is done in the details.
  await expect(dialog.getByRole('checkbox')).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect.poll(() => show(id).description).toContain('Plan line.');
  expect(show(id)).toMatchObject({ title: 'Draft me, rewritten', draft: 'human', taskStatus: 'todo', agentStatus: 'idle' });
  expect(show(id).description).toContain('## Notes');
  await expect(details(page).getByRole('region', { name: 'Draft' })).toBeVisible();

  // Finalize from the banner: the page shows the card without the banner.
  await details(page).getByRole('button', { name: 'Finalize' }).click();
  await expect.poll(() => show(id).draft).toBeNull();
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveText('Draft me, rewritten');
  await expect(details(page).getByRole('region', { name: 'Draft' })).toHaveCount(0);
  await expect(details(page).getByRole('button', { name: 'Open full screen (task)', exact: true })).toBeVisible();
  await expect(task(page, id).getByText('Draft', { exact: true })).toHaveCount(0);
});

test('Save keeps the task a draft, and Finalize hands it back', async ({ page }) => {
  await startFromDraft(page);
  const { dialog, editor } = await openEditor(page);
  await typeAtEnd(page, editor, 'Saved but still a draft.');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);

  expect(show(id)).toMatchObject({ draft: 'human' });
  expect(show(id).description).toContain('Saved but still a draft.');
  await expect(details(page).getByRole('region', { name: 'Draft' })).toBeVisible();
  await expect(details(page).getByRole('tabpanel')).toContainText('Saved but still a draft.');

  // Finalize from the banner.
  await details(page).getByRole('button', { name: 'Finalize' }).click();
  await expect(details(page).getByRole('region', { name: 'Draft' })).toHaveCount(0);
  expect(show(id).draft).toBeNull();
});

test('a failed save keeps the dialog and the text, and can be retried', async ({ page }) => {
  await startFromDraft(page);
  let fail = true;
  let patches = 0;
  await page.route(`**/api/projects/*/tasks/${id}`, async (route) => {
    if (route.request().method() !== 'PATCH') return route.fallback();
    patches += 1;
    if (!fail) return route.fallback();
    return route.fulfill({
      status: 500,
      contentType: 'application/json',
      body: JSON.stringify({ error: { code: 'database_error', message: 'x', reason: 'The storage is busy.' } }),
    });
  });
  const { dialog, editor } = await openEditor(page);
  await typeAtEnd(page, editor, 'Typed and not lost.');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();

  // The design's sentence is shown, never the server's reason, with a Retry; the dialog stays.
  await expect(dialog.getByRole('alert')).toContainText('Could not save. Your input is kept. Try again.');
  await expect(dialog.getByRole('alert')).not.toContainText('The storage is busy.');
  await expect(dialog).toBeVisible();
  expect(await editorValue(editor)).toContain('Typed and not lost.');
  await expect(dialog.getByText('You have unsaved changes.')).toBeVisible();
  expect(show(id)).toMatchObject({ body: SEED, draft: 'human' });

  // After a failure the primary button still reads "Save"; the alert's own Retry repeats the save.
  await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeEnabled();
  fail = false;
  await dialog.getByRole('alert').getByRole('button', { name: 'Retry' }).click();
  await expect(dialog).toHaveCount(0);
  expect(patches).toBe(2);
  expect(show(id).description).toContain('Typed and not lost.');
});

test('while it saves the dialog cannot be sent twice or closed', async ({ page }) => {
  await startFromDraft(page);
  let release!: () => void;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  let patches = 0;
  await page.route(`**/api/projects/*/tasks/${id}`, async (route) => {
    if (route.request().method() !== 'PATCH') return route.fallback();
    patches += 1;
    await gate;
    return route.fallback();
  });
  const { dialog, editor } = await openEditor(page);
  await typeAtEnd(page, editor, 'Slow save.');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();

  await expect(dialog.getByRole('button', { name: 'Cancel' })).toBeDisabled();
  await expect(dialog.getByRole('button', { name: 'Saving…' })).toBeDisabled();
  await expect(dialog.getByRole('button', { name: 'Close' })).toBeDisabled();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeVisible();
  expect(patches).toBe(1);

  release();
  await expect(dialog).toHaveCount(0);
  expect(patches).toBe(1);
  expect(show(id).description).toContain('Slow save.');
});

test('closing with unsaved changes asks first; closing without changes does not', async ({ page }) => {
  await startFromDraft(page);
  // No change: Close closes at once.
  let { dialog, editor } = await openEditor(page);
  await dialog.getByRole('button', { name: 'Close', exact: true }).first().click();
  await expect(dialog).toHaveCount(0);

  // A change: Cancel, Escape, and Close all ask; Keep editing returns to the text.
  ({ dialog, editor } = await openEditor(page));
  await typeAtEnd(page, editor, 'Changed text.');
  await expect(dialog.getByText('You have unsaved changes.')).toBeVisible();
  for (const close of [
    () => dialog.getByRole('button', { name: 'Cancel' }).click(),
    () => page.keyboard.press('Escape'),
    () => dialog.getByRole('button', { name: 'Close' }).click(),
  ]) {
    await close();
    const ask = page.getByRole('alertdialog').or(page.getByRole('dialog', { name: 'Discard changes?' }));
    await expect(ask.getByText('You have unsaved changes. If you close now, what you entered will be lost.')).toBeVisible();
    await ask.getByRole('button', { name: 'Keep editing' }).click();
    await expect(ask).toHaveCount(0);
    expect(await editorValue(editor)).toContain('Changed text.');
  }

  // Discard and close drops the text, and nothing was saved.
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await page.getByRole('button', { name: 'Discard and close' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(show(id)).toMatchObject({ body: SEED, draft: 'human' });

  // The next time the dialog opens with the stored text.
  ({ dialog, editor } = await openEditor(page));
  expect(await editorValue(editor)).not.toContain('Changed text.');
});

test('a body of exactly 50,000 characters saves, and one more cannot be saved', async ({ page }) => {
  await startFromDraft(page);
  const { dialog, editor } = await openEditor(page);
  const counter = dialog.locator('.editor__counter');
  const shown = async () => Number((await counter.textContent())!.split('/')[0].replace(/,/g, '').trim());
  await editor.getByText('Old text.').click();
  await page.keyboard.press('End');
  // One insertion of the text, as a paste or an input method would deliver it; then the rest up to the limit.
  // The counter counts the Markdown the editor writes, so the count is read rather than computed from the seed.
  await page.keyboard.insertText('あ'.repeat(40_000));
  await expect.poll(shown).toBeGreaterThan(40_000);
  // The counter follows the typing a moment later: read the settled count.
  await waitUntilStable(shown);
  await page.keyboard.insertText('あ'.repeat(50_000 - (await shown())));
  await expect(dialog.locator('.editor__counter', { hasText: '50,000 / 50,000' })).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeEnabled();

  // One character over: the count turns to the danger color, the limit is explained, and nothing can be saved.
  await page.keyboard.insertText('い');
  const over = dialog.locator('.editor__counter', { hasText: '50,001 / 50,000' });
  await expect(over).toBeVisible();
  const color = await over.evaluate((element) => getComputedStyle(element).color);
  const normal = await dialog.getByText('Description (Markdown)').first().evaluate((element) => getComputedStyle(element).color);
  expect(color).not.toBe(normal);
  await expect(dialog.getByText('Over the 50,000-character limit. Remove 1 character.')).toBeVisible();
  await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeDisabled();
  expect(show(id).body).toBe(SEED);

  await page.keyboard.press('Backspace');
  await expect(dialog.locator('.editor__counter', { hasText: '50,000 / 50,000' })).toBeVisible();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  const stored = show(id);
  // The limit counts the body; the frontmatter the product writes around it is not counted.
  const storedBody = stored.description.replace(/^---\n[\s\S]*?\n---\n\n/, '');
  expect([...storedBody].length).toBe(50_000);
  expect(stored.description).toContain('あ'.repeat(40_000));
  expect(stored.draft).toBe('human');
});

test('every task offers Preview, and a running task opens it read-only', async ({ page }) => {
  await task(page, 11).click();
  await expect(details(page).getByRole('heading', { level: 2 })).toBeVisible();
  await expect(details(page).getByRole('button', { name: 'Make draft' }), 'running').toHaveCount(0);
  expect(await toolbarLabels(page)).toEqual(['Open full screen (task)', 'Archive task']);
  // An idle Doing card, a Pending card, and a Done card offer it too.
  for (const idle of [13, 12, 8]) {
    await task(page, idle).click();
    await expect(details(page).getByRole('button', { name: 'Open full screen (task)', exact: true })).toBeVisible();
  }
  // The running card opens the preview, but only to read it.
  await task(page, 11).click();
  await details(page).getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: /^#11 Task preview/ });
  await expect(dialog).toHaveAttribute('data-read-only', '');
  await expect(dialog.getByRole('textbox', { name: 'Title', exact: true })).toBeDisabled();
  expect(show(11).draft).toBeNull();
});

test('the toolbar puts archive at the right end; its confirmation sits above the tabs and is cancelled or confirmed', async ({
  page,
}) => {
  await startFromDraft(page);
  const toolbar = details(page).getByRole('toolbar', { name: 'Task actions' });
  const edit = toolbar.getByRole('button', { name: 'Open full screen (task)', exact: true });
  const archive = toolbar.getByRole('button', { name: 'Archive task' });
  const editBox = (await edit.boundingBox())!;
  const archiveBox = (await archive.boundingBox())!;
  expect(archiveBox.x).toBeGreaterThan(editBox.x + editBox.width - 1);
  // The right end of the actions is the right end of the panel header, above the tabs.
  const header = (await details(page).locator('.detail__top').boundingBox())!;
  const panel = (await details(page).boundingBox())!;
  expect(archiveBox.x + archiveBox.width).toBeLessThanOrEqual(panel.x + panel.width);
  expect(Math.abs(archiveBox.y + archiveBox.height / 2 - (header.y + header.height / 2))).toBeLessThan(header.height);
  const tabs = (await details(page).getByRole('tablist').boundingBox())!;

  await archive.click();
  const ask = `Archive #${id} "Draft me"? You can restore it from the archive.`;
  const confirm = details(page).getByRole('group', { name: ask });
  await expect(confirm).toBeVisible();
  // The confirmation is above the tab row, which moved down to make room.
  const confirmBox = (await confirm.boundingBox())!;
  const tabsNow = (await details(page).getByRole('tablist').boundingBox())!;
  expect(confirmBox.y + confirmBox.height).toBeLessThanOrEqual(tabsNow.y + 1);
  expect(tabsNow.y).toBeGreaterThan(tabs.y);
  await confirm.getByRole('button', { name: 'Cancel' }).click();
  await expect(confirm).toHaveCount(0);
  expect(listTasks(mainProject).map((item) => item.id)).toContain(id);

  // A failed archive keeps the draft and confirmation; retry succeeds.
  let fail = true;
  await page.route(`**/api/projects/*/tasks/${id}/archive`, async (route) => {
    if (route.request().method() !== 'POST' || !fail) return route.fallback();
    return route.fulfill({ status: 500, body: 'no' });
  });
  await archive.click();
  await confirm.getByRole('button', { name: 'Archive', exact: true }).click();
  await expect(confirm.getByRole('alert').or(details(page).getByRole('alert'))).toHaveText('Could not archive the task. Try again.');
  expect(listTasks(mainProject).map((item) => item.id)).toContain(id);
  fail = false;
  await confirm.getByRole('button', { name: 'Archive', exact: true }).click();
  await expect(task(page, id)).toHaveCount(0);
  await expect(details(page)).toContainText('Select a task to see its details.');
  expect(listTasks(mainProject).map((item) => item.id)).not.toContain(id);
});

test('a person can still move a draft task by dragging it', async ({ page }) => {
  await startFromDraft(page);
  const source = (await task(page, id).boundingBox())!;
  const target = (await page.getByRole('region', { name: 'Doing' }).boundingBox())!;
  await page.mouse.move(source.x + source.width / 2, source.y + source.height / 2);
  await page.mouse.down();
  await page.mouse.move(source.x + source.width / 2 + 24, source.y + source.height / 2, { steps: 4 });
  await page.mouse.move(target.x + 100, target.y + 100, { steps: 12 });
  await page.mouse.up();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.getByRole('region', { name: 'Doing' }).getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) })).toBeVisible();
  expect(show(id)).toMatchObject({ taskStatus: 'doing', draft: 'human' });
  await expect(details(page).getByRole('region', { name: 'Draft' })).toBeVisible();
});
