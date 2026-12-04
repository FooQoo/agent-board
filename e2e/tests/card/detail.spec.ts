import { answerButton, answerNote, laterButton, openAnswer } from '../../helpers/answer';
import { mainProject, resetBoard } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { waitForSync } from '../../helpers/ui';

// The details panel beside the board: what a card shows when it is selected, its history, and how the selection
// switches and closes. The seed is the eight sample cards (fixtures/agent-board.json), put back before every test.
test.beforeEach(async ({ page }) => {
  resetBoard(mainProject);
  await page.goto('/');
  await waitForSync(page);
});

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

test('with no task selected the panel shows a hint', async ({ page }) => {
  await expect(details(page)).toContainText('Select a task to see its details.');
  await expect(details(page).getByRole('button', { name: 'Close details' })).toHaveCount(0);
  await expect(details(page).getByRole('button', { name: 'Archive task' })).toHaveCount(0);
});

test('selecting a task shows its state and its description with line breaks', async ({ page }) => {
  await task(page, 13).click();
  const panel = details(page);
  await expect(panel).toContainText('#13');
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Check the board display');
  // A task in progress shows the agent's state only, not its lane.
  await expect(panel).toContainText('Idle');
  await expect(panel).not.toContainText('Doing');
  await expect(panel.getByRole('tab', { name: 'Description' })).toHaveAttribute('aria-selected', 'true');
  await expect(task(page, 13)).toHaveAttribute('aria-current', 'true');

  // The description is shown as written, with its line break kept.
  const description = panel.getByRole('tabpanel').getByText('Check the layout at 1280, 800, and 480 px.');
  expect(await description.evaluate((element) => (element as HTMLElement).innerText)).toBe(
    'Check the layout at 1280, 800, and 480 px.\nLook for horizontal scrolling.',
  );
});

test('a card that awaits an answer is answered in its dialog, and Later closes it without sending', async ({ page }) => {
  await task(page, 12).click();
  await expect(details(page)).toContainText('Awaiting answer');
  // The request is answered on the card, so the details do not repeat it.
  await expect(details(page).getByRole('region', { name: 'The agent is waiting for your answer' })).toHaveCount(0);
  // The card shows only the button; the answer is entered in its dialog, and Later closes it without sending.
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await openAnswer(page);
  await answerNote(page).fill('Typed in place');
  await laterButton(page).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  // Nothing was sent: the question is still open on the card, and the dialog opens with an empty note.
  await expect(answerButton(page, 12)).toBeVisible();
  await openAnswer(page);
  await expect(answerNote(page)).toHaveValue('');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('the panel shows the run state of a Doing card, and a column and no run state for a Done card', async ({ page }) => {
  const panel = details(page);
  await task(page, 11).click();
  await expect(panel).toContainText('Running');
  await expect(panel).not.toContainText('Waiting for confirmation');

  // A card outside Doing has a column and no run state. The actions are the toolbar beside the tabs.
  await task(page, 8).click();
  await expect(panel).toContainText('Done');
  const toolbar = panel.getByRole('toolbar', { name: 'Task actions' });
  await expect(toolbar.getByRole('button', { name: 'Open full screen (task)' })).toBeVisible();
  await expect(toolbar.getByRole('button', { name: 'Archive task' })).toBeVisible();
  await expect(panel.getByText(/^(Idle|Running|Paused|Awaiting answer)$/)).toHaveCount(0);
});

test('History shows datetime and recorded reasons newest first', async ({ page }) => {
  await task(page, 8).click();
  await details(page).getByRole('tab', { name: /^History/ }).click();
  const history = details(page).getByRole('tabpanel').getByRole('list');
  await expect(history.getByRole('listitem')).toHaveText([
    /^10\/02 09:48Moved task from Doing to Done.$/,
    /^10\/01 16:30Moved task from Todo to Doing.$/,
    /^10\/01 16:00Created task in Todo.$/,
  ]);
  await expect(history.getByRole('img')).toHaveCount(0);
  await expect(details(page).getByRole('tab', { name: 'History 3' })).toHaveAttribute('aria-selected', 'true');

  // Another card opens on the description again.
  await task(page, 14).click();
  await expect(details(page).getByRole('tab', { name: 'Description' })).toHaveAttribute('aria-selected', 'true');
  await details(page).getByRole('tab', { name: /^History/ }).click();
  await expect(history.getByRole('listitem')).toHaveText([/^10\/02 03:00Created task in Todo.$/]);
});

test('selecting another task switches the panel, and Close details clears it', async ({ page }) => {
  const panel = details(page);
  await task(page, 8).click();
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Initialize the board');

  await task(page, 9).click();
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Return the task list as JSON');
  await expect(task(page, 8)).toHaveAttribute('aria-current', 'false');
  await expect(task(page, 9)).toHaveAttribute('aria-current', 'true');

  await panel.getByRole('button', { name: 'Close details' }).click();
  await expect(panel).toContainText('Select a task to see its details.');
  await expect(task(page, 9)).toHaveAttribute('aria-current', 'false');
  await expect(panel.getByRole('heading', { level: 2 })).toHaveCount(0);
});

test('opening, switching, and closing the panel never moves the board', async ({ page }) => {
  const board = page.getByRole('main');
  const probes = [11, 12, 14, 9];
  const measure = async () => ({
    board: await board.boundingBox(),
    tasks: await Promise.all(probes.map((id) => task(page, id).boundingBox())),
    todo: await page.getByRole('region', { name: 'Todo' }).boundingBox(),
  });

  const initial = await measure();
  expect(initial.board!.width).toBeGreaterThan(0);

  for (const id of [11, 12, 8]) {
    await task(page, id).click();
    await expect(task(page, id)).toHaveAttribute('aria-current', 'true');
    expect(await measure()).toEqual(initial);
  }
  await details(page).getByRole('button', { name: 'Close details' }).click();
  await expect(details(page)).toContainText('Select a task to see its details.');
  expect(await measure()).toEqual(initial);
});
