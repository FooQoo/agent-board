import { card, cards, dragCardToLane, laneOf, lane, notice } from '../../helpers/board-ui';
import { cliOk, defaultAcceptanceBody, mainProject, nextTaskId, resetBoard } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { waitForSync } from '../../helpers/ui';

// When a person sends a Backlog card to Todo, the other Backlog cards of its epic go with it in one request.

/** Epic MOVE with three Backlog cards, an epic LATER with one, and a card without an epic. */
function seedEpics(): number[] {
  resetBoard(mainProject);
  for (const id of ['MOVE', 'LATER']) {
    cliOk(mainProject, ['epic', 'add', id, '--name', id, '--actor', 'human']);
  }
  const first = nextTaskId(mainProject);
  const plan = [
    ['Move plan 1', 'MOVE'],
    ['Move plan 2', 'MOVE'],
    ['Move plan 3', 'MOVE'],
    ['Later plan', 'LATER'],
    ['Loose plan', null],
  ] as const;
  for (const [title, epic] of plan) {
    const args = ['add', title, `--desc=${defaultAcceptanceBody}`, '--assignee', 'ai', '--actor', 'ai', '--backlog'];
    if (epic) args.push('--epic', epic);
    cliOk(mainProject, args);
  }
  return [0, 1, 2, 3, 4].map((offset) => first + offset);
}

const lanes = (ids: number[]) => ids.map(laneOf);

async function openBoard(page: Page): Promise<void> {
  await page.goto('/');
  await waitForSync(page);
  await expect(cards(page, 'Backlog')).toHaveCount(5);
}

test('the PC board moves the whole epic picked as one cell, in one request, and names it in a notice', async ({ page }) => {
  const ids = seedEpics();
  await openBoard(page);
  const backlog = lane(page, 'Backlog');
  await backlog.getByRole('button', { name: 'Select cards to send to Todo' }).click();
  const cell = backlog.getByRole('checkbox', { name: 'Select all cards of MOVE' });

  // The epic's cards have no check of their own: pressing a card picks its whole epic.
  await expect(backlog.getByRole('checkbox', { name: `Select #${ids[1]}` })).toHaveCount(0);
  await backlog.getByRole('button', { name: /Move plan 2/ }).click();
  await expect(cell).toBeChecked();
  await expect(backlog.getByText('3 cards will move (epic MOVE)')).toBeVisible();
  const requests: string[] = [];
  page.on('request', (request) => {
    if (request.method() === 'POST' && /\/tasks(\/\d+)?\/send$/.test(request.url())) requests.push(request.url());
  });
  await backlog.getByRole('button', { name: 'Send to Todo (3)' }).click();
  await expect.poll(() => lanes(ids)).toEqual(['todo', 'todo', 'todo', 'backlog', 'backlog']);
  expect(requests).toHaveLength(1);
  await expect(notice(page, 'Epic MOVE: 3 cards moved to Todo')).toBeVisible();
});

test('a card without an epic goes alone, and the epic cell picks and clears its whole epic', async ({ page }) => {
  const ids = seedEpics();
  await openBoard(page);
  const backlog = lane(page, 'Backlog');
  await backlog.getByRole('button', { name: 'Select cards to send to Todo' }).click();
  const cell = backlog.getByRole('checkbox', { name: 'Select all cards of MOVE' });
  await cell.click();
  await expect(cell).toBeChecked();
  await expect(backlog.getByText('3 cards will move (epic MOVE)')).toBeVisible();
  await cell.click();
  await expect(cell).not.toBeChecked();
  // The card without an epic keeps its own check and goes alone.
  await backlog.getByRole('checkbox', { name: `Select #${ids[4]}` }).click();
  await expect(backlog.getByText('1 card will move')).toBeVisible();
  await backlog.getByRole('button', { name: 'Send to Todo (1)' }).click();
  await expect.poll(() => lanes(ids)).toEqual(['backlog', 'backlog', 'backlog', 'backlog', 'todo']);
  await expect(notice(page)).toHaveCount(0);
});

test('dragging one epic card to Todo moves its epic with it, and the details send another epic after it', async ({ page }) => {
  const ids = seedEpics();
  await openBoard(page);
  await dragCardToLane(page, card(page, 'Backlog', /Move plan 2/), lane(page, 'Todo'));
  await expect.poll(() => lanes(ids)).toEqual(['todo', 'todo', 'todo', 'backlog', 'backlog']);
  await expect(notice(page, 'Epic MOVE: 3 cards moved to Todo')).toBeVisible();
  // The card that was dragged says a person sent it; each card that came along has one entry that says why.
  const reasons = (id: number) =>
    JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task.history.map((entry: { reason: string }) => entry.reason);
  const series = (id: number) => reasons(id).filter((reason: string) => reason.includes("as part of the epic's series"));
  expect(series(ids[0])).toHaveLength(1);
  expect(series(ids[2])).toHaveLength(1);
  expect(series(ids[1])).toHaveLength(0);

  // The details' button is a person's move of one card too.
  await card(page, 'Backlog', /Later plan/).click();
  await page.getByRole('button', { name: 'Send to Todo', exact: true }).click();
  await expect.poll(() => lanes(ids)).toEqual(['todo', 'todo', 'todo', 'todo', 'backlog']);
});

test('two epics in one move are both named in the notice', async ({ page }) => {
  const ids = seedEpics();
  await openBoard(page);
  const backlog = lane(page, 'Backlog');
  await backlog.getByRole('button', { name: 'Select cards to send to Todo' }).click();
  await backlog.getByRole('checkbox', { name: 'Select all cards of MOVE' }).click();
  await backlog.getByRole('checkbox', { name: 'Select all cards of LATER' }).click();
  await backlog.getByRole('button', { name: 'Send to Todo (4)' }).click();
  await expect.poll(() => lanes(ids)).toEqual(['todo', 'todo', 'todo', 'todo', 'backlog']);
  const sent = notice(page, /^4 cards moved to Todo/);
  await expect(sent).toContainText('MOVE 3 cards');
  await expect(sent).toContainText('LATER 1 card');
});
