import { card, dragCardToLane, grabAndMoveTo, holdRequests, laneCount, laneOf, lane, notice } from '../../helpers/board-ui';
import { cliOk, defaultAcceptanceBody, mainProject, nextTaskId, resetBoard } from '../../helpers/cli';
import { expect, test } from '../../helpers/fixtures';
import { waitForSync } from '../../helpers/ui';

// The Backlog lane and the send-to-Todo operation on the PC board: a selection that sends several cards, a
// drag that sends one or the picked ones, the details' button, and the way back from Todo.

/** Three plans in the Backlog; the second has an open question. */
function seedBacklog(): number[] {
  resetBoard(mainProject);
  const first = nextTaskId(mainProject);
  const ids = [first, first + 1, first + 2];
  for (const [index, id] of ids.entries()) {
    cliOk(mainProject, ['add', `Backlog plan ${index + 1}`, `--desc=${defaultAcceptanceBody}`, '--assignee', 'ai', '--actor', 'ai', '--backlog']);
    expect(laneOf(id)).toBe('backlog');
  }
  cliOk(mainProject, [
    'message', 'ask', '--actor', 'ai', '--no-wait', '--kind', 'decision', '--task', String(ids[1]), '--questions-json',
    JSON.stringify({ questions: [{ body: 'Which release name should the plan use?' }] }),
  ]);
  return ids;
}

async function openBoard(page: import('@playwright/test').Page): Promise<void> {
  await page.goto('/');
  await waitForSync(page);
  // The board reads the question through the server's index, which can lag the CLI by a moment.
  await expect(lane(page, 'Backlog').getByText('Open question')).toBeVisible();
}

const selectCards = (page: import('@playwright/test').Page) =>
  lane(page, 'Backlog').getByRole('button', { name: 'Select cards to send to Todo' }).click();

test('the Backlog lane sends the picked cards to Todo', async ({ page }) => {
  const [a, b, c] = seedBacklog();
  await openBoard(page);
  const backlog = lane(page, 'Backlog');
  await expect(laneCount(page, 'Backlog', 3)).toBeVisible();

  // The lane header's button starts the selection mode; the bar sends the picked cards.
  await selectCards(page);
  await backlog.getByRole('checkbox', { name: `Select #${a}` }).click();
  await backlog.getByRole('checkbox', { name: `Select #${c}` }).click();
  await expect(backlog.getByText('2 selected')).toBeVisible();
  await backlog.getByRole('button', { name: 'Send to Todo (2)' }).click();
  await expect.poll(() => [laneOf(a), laneOf(b), laneOf(c)]).toEqual(['todo', 'backlog', 'todo']);
  await expect(laneCount(page, 'Backlog', 1)).toBeVisible();
  // A send that went through says nothing: the cards moving is the answer.
  await expect(notice(page)).toHaveCount(0);
});

test('a card with an open question is sent only after the warning is confirmed', async ({ page }) => {
  const [, b] = seedBacklog();
  await openBoard(page);
  const backlog = lane(page, 'Backlog');
  await selectCards(page);
  await backlog.getByRole('checkbox', { name: `Select #${b}` }).click();
  await backlog.getByRole('button', { name: 'Send to Todo (1)' }).click();
  const dialog = page.getByRole('dialog', { name: 'Send to Todo' });
  await expect(dialog.getByRole('alert')).toContainText(`#${b}`);
  const send = dialog.getByRole('button', { name: 'Send to Todo' });
  await expect(send).toBeDisabled();
  // Cancelling changes nothing, and the selection stays.
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  expect(laneOf(b)).toBe('backlog');
  await expect(backlog.getByRole('checkbox', { name: `Select #${b}` })).toBeChecked();
  await backlog.getByRole('button', { name: 'Send to Todo (1)' }).click();
  await dialog.getByRole('checkbox').check();
  await send.click();
  await expect.poll(() => laneOf(b)).toBe('todo');
  await expect(notice(page)).toHaveCount(0);
});

test('the picked cards are grabbed together and dropped on the Todo lane', async ({ page }) => {
  const [a, , c] = seedBacklog();
  await openBoard(page);
  const backlog = lane(page, 'Backlog');
  await selectCards(page);
  await backlog.getByRole('checkbox', { name: `Select #${a}` }).click();
  await backlog.getByRole('checkbox', { name: `Select #${c}` }).click();
  await dragCardToLane(page, backlog.getByRole('button', { name: /Backlog plan 1/ }), lane(page, 'Todo'));
  await expect.poll(() => [laneOf(a), laneOf(c)]).toEqual(['todo', 'todo']);
});

test('the picked cards are dropped on the Doing lane, which names the lane in the result', async ({ page }) => {
  const [a, b, c] = seedBacklog();
  await openBoard(page);
  const backlog = lane(page, 'Backlog');
  await selectCards(page);
  await backlog.getByRole('checkbox', { name: `Select #${a}` }).click();
  await backlog.getByRole('checkbox', { name: `Select #${c}` }).click();
  await grabAndMoveTo(page, backlog.getByRole('button', { name: /Backlog plan 1/ }), lane(page, 'Doing'));
  await expect(lane(page, 'Doing')).toHaveAttribute('data-drop-target', 'true');
  await page.mouse.up();
  await expect.poll(() => [laneOf(a), laneOf(b), laneOf(c)]).toEqual(['doing', 'backlog', 'doing']);
});

// Single-card moves and the multi-select are separate flows: a plain drag of one card, and the details' button, are
// normal lane moves (in the target lane at once, no counts notice, one request for that card).
test('a plain drag of one Backlog card shows it in Todo before the server answers, and says nothing after', async ({ page }) => {
  const [a, b, c] = seedBacklog();
  await openBoard(page);
  const hold = await holdRequests(page, /\/tasks\/\d+\/send$/);
  await dragCardToLane(page, card(page, 'Backlog', /Backlog plan 1/), lane(page, 'Todo'));
  // The request is still open, and the card is already in Todo.
  await expect(card(page, 'Todo', /Backlog plan 1/)).toBeVisible();
  await expect(laneCount(page, 'Backlog', 2)).toBeVisible();
  expect(laneOf(a)).toBe('backlog');
  hold.release();
  await expect.poll(() => [laneOf(a), laneOf(b), laneOf(c)]).toEqual(['todo', 'backlog', 'backlog']);
  // One request for that card only: no batch, no selection mode, no notice.
  expect(hold.seen).toHaveLength(1);
  await expect(page.getByRole('region', { name: 'Send selected cards' })).toHaveCount(0);
  await expect(notice(page)).toHaveCount(0);
});

test('a refused single move puts the card back in the Backlog and says why', async ({ page }) => {
  const [a] = seedBacklog();
  await openBoard(page);
  await page.route(/\/tasks\/\d+\/send$/, (route) =>
    route.fulfill({ status: 409, contentType: 'application/json', body: JSON.stringify({ error: { code: 'conflict', message: 'Refused for the test.' } }) }),
  );
  await dragCardToLane(page, card(page, 'Backlog', /Backlog plan 1/), lane(page, 'Todo'));
  await expect(notice(page)).toBeVisible();
  await expect(card(page, 'Backlog', /Backlog plan 1/)).toBeVisible();
  await expect(card(page, 'Todo', /Backlog plan 1/)).toHaveCount(0);
  expect(laneOf(a)).toBe('backlog');
});

test("the details' send button is a normal move: the card is in Todo at once, and no notice follows", async ({ page }) => {
  const [a] = seedBacklog();
  await openBoard(page);
  const hold = await holdRequests(page, /\/tasks\/\d+\/send$/);
  await card(page, 'Backlog', /Backlog plan 1/).click();
  const detail = page.getByRole('complementary', { name: 'Task details' });
  await detail.getByRole('button', { name: 'Send to Todo' }).click();
  await expect(card(page, 'Todo', /Backlog plan 1/)).toBeVisible();
  expect(laneOf(a)).toBe('backlog');
  hold.release();
  await expect.poll(() => laneOf(a)).toBe('todo');
  await expect(notice(page)).toHaveCount(0);
});

test('the card details say the plan is not started yet and send it to Todo', async ({ page }) => {
  const [a] = seedBacklog();
  await openBoard(page);
  await card(page, 'Backlog', /Backlog plan 1/).click();
  const detail = page.getByRole('complementary', { name: 'Task details' });
  await expect(detail.getByText('not started yet', { exact: false })).toBeVisible();
  await detail.getByRole('button', { name: 'Send to Todo' }).click();
  await expect.poll(() => laneOf(a)).toBe('todo');
});

test('a single Backlog card with an open question is dropped on Done only after the warning is confirmed', async ({ page }) => {
  const [, b] = seedBacklog();
  await openBoard(page);
  await dragCardToLane(page, card(page, 'Backlog', /Backlog plan 2/), lane(page, 'Done'));
  const dialog = page.getByRole('dialog', { name: 'Move to Done' });
  await expect(dialog.getByRole('alert')).toContainText(`#${b}`);
  expect(laneOf(b)).toBe('backlog');
  await dialog.getByRole('checkbox').check();
  await dialog.getByRole('button', { name: 'Move to Done' }).click();
  await expect.poll(() => laneOf(b)).toBe('done');
  await expect(notice(page)).toHaveCount(0);
});

test('a Todo card that has not been started is dropped back on the Backlog lane', async ({ page }) => {
  resetBoard(mainProject);
  const id = nextTaskId(mainProject);
  cliOk(mainProject, ['add', 'Return me', '--assignee', 'ai', '--actor', 'human']);
  expect(laneOf(id)).toBe('todo');
  await page.goto('/');
  await waitForSync(page);
  await dragCardToLane(page, card(page, 'Todo', /Return me/), lane(page, 'Backlog'));
  await expect.poll(() => laneOf(id)).toBe('backlog');
  await expect(card(page, 'Backlog', /Return me/)).toBeVisible();
});

test("a Todo card that has been started is refused with the server's reason and stays in Todo", async ({ page }) => {
  resetBoard(mainProject);
  const id = nextTaskId(mainProject);
  cliOk(mainProject, ['add', 'Already started', '--assignee', 'ai', '--actor', 'human']);
  cliOk(mainProject, ['result', 'add', String(id), '--summary=Work began.', '--actor', 'ai']);
  await page.goto('/');
  await waitForSync(page);
  await dragCardToLane(page, card(page, 'Todo', /Already started/), lane(page, 'Backlog'));
  await expect(notice(page, 'Only a Todo card that has not been started can go back to the Backlog.')).toBeVisible();
  expect(laneOf(id)).toBe('todo');
});
