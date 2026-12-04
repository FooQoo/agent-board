import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { answerButton, openAnswer, sendAnswer } from '../../helpers/answer';
import { closeMessages } from '../../helpers/answer-flow';
import { openAskAi } from '../../helpers/ask-ai';
import { card, cards, dragCardToLane, lane, laneCount, notice } from '../../helpers/board-ui';
import { askArgs, cliOk, decisionJson, mainProject, nextTaskId, resetBoard, taskBody, workspace } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { waitForSync } from '../../helpers/ui';

// The board follows the files without a reload: CLI changes, a drag and its refusal, the open details, and the
// dialogs that hold an update back. The seed is the eight sample cards (fixtures/agent-board.json), put back first.

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const taskStatus = (id: number) => JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task.taskStatus as string;

/** Put the seed back, open the board, and mark the page so that a reload would be noticed. Returns the next card ID. */
async function openBoard(page: Page): Promise<number> {
  resetBoard(mainProject);
  const fresh = nextTaskId(mainProject);
  await page.goto('/');
  await waitForSync(page);
  await expect(cards(page, 'Todo')).toHaveCount(3);
  // A marker that a reload would wipe: every change below must arrive without one.
  await page.evaluate(() => {
    (window as unknown as { __opened: boolean }).__opened = true;
  });
  return fresh;
}

async function notReloaded(page: Page): Promise<void> {
  expect(await page.evaluate(() => (window as unknown as { __opened?: boolean }).__opened)).toBe(true);
}

test('agboard add shows a new task without reloading', async ({ page }) => {
  const fresh = await openBoard(page);
  cliOk(mainProject, ['add', 'Added while open', '--desc=From the CLI']);
  await expect(card(page, 'Todo', fresh)).toHaveAccessibleName(new RegExp(`^#${fresh} AI 0/1 Added while open \\d\\d/\\d\\d \\d\\d:\\d\\d$`));
  await expect(page.getByRole('contentinfo')).toContainText('9 tasks');
  await expect(laneCount(page, 'Todo', 4)).toBeVisible();
  // New Todo cards go to the end.
  await expect(cards(page, 'Todo').last()).toHaveText(new RegExp(`^#${fresh}(?!\\d)`));
  await notReloaded(page);
});

test('agboard mv moves a task without reloading', async ({ page }) => {
  await openBoard(page);
  cliOk(mainProject, ['mv', '16', 'doing']);
  await expect(card(page, 'Doing', 16)).toHaveAccessibleName(/^#16 AI Idle 0\/1 Refine the empty board /);
  await expect(cards(page, 'Todo')).toHaveCount(2);
  await expect(cards(page, 'Doing')).toHaveCount(4);

  // A card finished just now goes to the top of Done.
  cliOk(mainProject, ['mv', '16', 'done']);
  await expect(cards(page, 'Done').first()).toHaveText(/^#16(?!\d)/);
  await expect(cards(page, 'Done')).toHaveCount(3);
  await notReloaded(page);
});

test('a task for the user added from the CLI appears live', async ({ page }) => {
  const fresh = await openBoard(page);
  cliOk(mainProject, ['add', 'Review the release notes', '--assignee', 'human', '--actor', 'human', `--desc=${taskBody('Check the wording with the release owner.')}`]);
  const userTask = card(page, 'Todo', fresh);
  await expect(userTask).toHaveAccessibleName(new RegExp(`^#${fresh} User Review the release notes `));
  await userTask.click();
  await expect(details(page).getByRole('img', { name: 'User', exact: true })).toBeVisible();
  // A card of a person has no agent to choose.
  await expect(details(page).getByRole('combobox')).toHaveCount(0);

  await dragCardToLane(page, userTask, lane(page, 'Doing'));
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(card(page, 'Doing', fresh)).toBeVisible();
  await details(page).getByRole('tab', { name: /^History/ }).click();
  await expect(details(page).getByRole('listitem').first()).toContainText('Moved task from Todo to Doing');
});

test('agboard state and the question it waits on update the run state without reloading', async ({ page }) => {
  await openBoard(page);
  cliOk(mainProject, ['state', '13', 'running']);
  await expect(card(page, 'Doing', 13)).toHaveAccessibleName(/^#13 AI Running 0\/1 Check the board display /);

  const asked = JSON.parse(cliOk(mainProject, ['--json', ...askArgs('13', decisionJson('Waiting for a review'))]).stdout.split('\n')[0]);
  await expect(card(page, 'Doing', 13)).toHaveAccessibleName(/^#13 AI Awaiting answer 0\/1 Check the board display /);
  // The card offers the button only; the question is read in the dialog.
  await expect(lane(page, 'Doing').getByText('Waiting for a review')).toHaveCount(0);
  await expect(await openAnswer(page, 13)).toContainText('Waiting for a review');
  await page.keyboard.press('Escape');

  // The wait comes from the open question, so it ends when the question is withdrawn.
  cliOk(mainProject, ['message', 'withdraw', asked.questions[0].id, '--actor', 'ai']);
  await expect(card(page, 'Doing', 13)).toHaveAccessibleName(/^#13 AI Paused 0\/1 Check the board display /);
  await notReloaded(page);
});

test('an open task follows its move to another lane while its details stay open', async ({ page }) => {
  await openBoard(page);
  await card(page, 'Doing', 11).click();
  const panel = details(page);
  await expect(panel).toContainText('Running');

  // The details panel does not hold the stream's updates back: the card moves and stays selected.
  cliOk(mainProject, ['mv', '11', 'done']);
  await expect(cards(page, 'Done').first()).toHaveText(/^#11(?!\d)/);
  await expect(card(page, 'Done', 11)).toHaveAttribute('aria-current', 'true');
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Implement task moves');
  await expect(panel).toContainText('Done');
  // A done task shows no run state.
  await expect(panel).not.toContainText('Running');
  await panel.getByRole('tab', { name: /^History/ }).click();
  await expect(panel.getByRole('listitem').first()).toContainText('Moved task from Doing to Done; agent is idle.');
  await notReloaded(page);
});

test('dragging a task moves it at once, with no dialog and a generated reason', async ({ page }) => {
  await openBoard(page);
  const moveResponse = page.waitForResponse((response) => response.url().endsWith('/tasks/16/move') && response.request().method() === 'POST');
  await dragCardToLane(page, card(page, 'Todo', 16), lane(page, 'Doing'));
  const response = await moveResponse;
  expect(response.status(), await response.text()).toBe(200);
  expect(JSON.parse(response.request().postData() ?? '{}')).toEqual({ taskStatus: 'doing', fromStatus: 'todo' });
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(card(page, 'Doing', 16)).toHaveAccessibleName(/^#16 AI Idle 0\/1 Refine the empty board /);

  await card(page, 'Doing', 16).click();
  await details(page).getByRole('tab', { name: /^History/ }).click();
  await expect(details(page).getByRole('listitem').first()).toContainText('Moved task from Todo to Doing');
  await notReloaded(page);
});

// Every single-card lane move shows in its target lane before the server answers, and a refusal puts it back.
for (const viewport of [{ width: 1280, height: 900 }, { width: 1100, height: 900 }]) {
  test(`a drag between Todo, Doing and Done shows at once, at ${viewport.width}px`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await openBoard(page);
    let release: () => void = () => {};
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    await page.route('**/api/projects/*/tasks/16/move', async (route) => {
      await gate;
      await route.continue();
    });
    await dragCardToLane(page, card(page, 'Todo', 16), lane(page, 'Doing'));
    // The request is held, and the card is already in Doing.
    await expect(card(page, 'Doing', 16)).toBeVisible();
    await expect(card(page, 'Todo', 16)).toHaveCount(0);
    expect(taskStatus(16)).toBe('todo');
    release();
    await expect.poll(() => taskStatus(16)).toBe('doing');
    await expect(card(page, 'Doing', 16)).toBeVisible();
    await expect(notice(page)).toHaveCount(0);

    // Doing -> Done, held again.
    let releaseDone: () => void = () => {};
    const doneGate = new Promise<void>((resolve) => {
      releaseDone = resolve;
    });
    await page.unroute('**/api/projects/*/tasks/16/move');
    await page.route('**/api/projects/*/tasks/16/move', async (route) => {
      await doneGate;
      await route.continue();
    });
    await dragCardToLane(page, card(page, 'Doing', 16), lane(page, 'Done'));
    await expect(card(page, 'Done', 16)).toBeVisible();
    await expect(card(page, 'Doing', 16)).toHaveCount(0);
    expect(taskStatus(16)).toBe('doing');
    releaseDone();
    await expect.poll(() => taskStatus(16)).toBe('done');
    await expect(card(page, 'Done', 16)).toBeVisible();
    await notReloaded(page);
  });

  test(`a refused drag puts the card back and says so, at ${viewport.width}px`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await openBoard(page);
    await page.route('**/api/projects/*/tasks/16/move', (route) =>
      route.fulfill({ status: 500, contentType: 'application/json', body: JSON.stringify({ error: { reason: 'The move was refused.' } }) }),
    );
    await dragCardToLane(page, card(page, 'Todo', 16), lane(page, 'Doing'));
    await expect(notice(page, 'Could not move the task. It stays where it was.')).toBeVisible();
    await expect(card(page, 'Todo', 16)).toBeVisible();
    await expect(card(page, 'Doing', 16)).toHaveCount(0);
    expect(taskStatus(16)).toBe('todo');
  });
}

test('a move after an external lane change is refused, the card returns to its lane, and a notice says so', async ({ page }) => {
  await openBoard(page);
  const before = JSON.parse(cliOk(mainProject, ['show', '16', '--json']).stdout).task.history.length;
  // The page still shows #16 in Todo when the CLI moves it to Done. The page's move starts from Todo, so
  // the server refuses it, writes nothing, and names where the task is now.
  await page.route('**/api/projects/*/tasks/16/move', async (route) => {
    cliOk(mainProject, ['mv', '16', 'done', '--actor', 'human']);
    await route.continue();
  });
  await dragCardToLane(page, card(page, 'Todo', 16), lane(page, 'Doing'));
  await expect(notice(page, 'This task was moved by another change, so it was not moved. It is now in Done.')).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(card(page, 'Done', 16)).toBeVisible();
  await expect(card(page, 'Doing', 16)).toHaveCount(0);
  expect(JSON.parse(cliOk(mainProject, ['show', '16', '--json']).stdout).task.history).toHaveLength(before + 1);
  await notReloaded(page);
});

test('the details panel does not hold updates, and an answer shows at once', async ({ page }) => {
  await openBoard(page);
  await card(page, 'Done', 8).click();
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveText('Initialize the board');

  // A change from the CLI reaches the board while the panel is open, and the panel stays open.
  cliOk(mainProject, ['mv', '16', 'doing']);
  await expect(card(page, 'Doing', 16)).toBeVisible();
  await expect(card(page, 'Todo', 16)).toHaveCount(0);
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveText('Initialize the board');

  // An answer shows at once: the request is gone and the card is idle.
  await expect(answerButton(page)).toBeVisible();
  await sendAnswer(page, 12, { choice: 'Keep compatibility (recommended)', text: 'Keep the current database name.\nDo not migrate or delete user data.' });
  await closeMessages(page);
  await expect(answerButton(page)).toHaveCount(0);
  await expect(card(page, 'Doing', 12)).toHaveAccessibleName(/^#12 AI Paused /);
  await card(page, 'Doing', 12).click();
  await details(page).getByRole('tab', { name: /^History/ }).click();
  await expect(details(page).getByRole('listitem').first()).toContainText('Do not migrate or delete user data.');
  await expect(details(page).getByRole('region', { name: 'The agent is waiting for your answer' })).toHaveCount(0);
});

test('a dialog holds an update back while it is open and for 3 seconds after it closes', async ({ page, context }) => {
  await openBoard(page);
  // A second page with no dialog open watches the same board: once its stream shows the change, the stream has told
  // this page of it too, while the dialog is open here.
  const watcher = await context.newPage();
  await watcher.goto(page.url());
  await waitForSync(watcher);
  await expect(card(watcher, 'Doing', 15)).toHaveCount(0);
  await page.bringToFront();
  // The Ask AI dialog closes without sending, so nothing reads the board at once.
  const create = await openAskAi(page);
  cliOk(mainProject, ['mv', '15', 'doing']);
  await expect(card(watcher, 'Doing', 15)).toBeVisible();
  await watcher.close();
  await expect(lane(page, 'Doing').getByRole('button', { name: /^#15 /, includeHidden: true })).toHaveCount(0);
  await create.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(create).toHaveCount(0);
  // After the wait it is shown, with no reload.
  await expect(card(page, 'Doing', 15)).toBeVisible({ timeout: 15_000 });
  await notReloaded(page);
});

test('a file written directly into the shared folder shows on the open board', async ({ page }) => {
  await openBoard(page);
  await card(page, 'Doing', 13).click();
  await expect(details(page)).toContainText('Check the layout at 1280, 800, and 480 px.');

  // A TASK.md saved with an ordinary file write changes the card: the page follows with no reload and no manual step.
  const file = path.join(workspace(mainProject).folder, 'tasks', '13', 'TASK.md');
  writeFileSync(file, readFileSync(file, 'utf8').replace('Check the layout', 'Checked in the file. Check the layout'));
  // The text is read again when the card is opened again, with retries until the file's change shows.
  await details(page).getByRole('button', { name: 'Close details' }).click();
  await expect(async () => {
    await card(page, 'Doing', 13).click();
    await expect(details(page)).toContainText('Checked in the file.', { timeout: 1_000 });
  }).toPass({ timeout: 20_000 });
  await notReloaded(page);
});
