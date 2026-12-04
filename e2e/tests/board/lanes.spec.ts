import { mainProject, resetBoard } from '../../helpers/cli';
import { card, cards, lane } from '../../helpers/board-ui';
import { expect, fixedInstant, pinClock, test } from '../../helpers/fixtures';
import { waitForSync } from '../../helpers/ui';

// The board's lanes and cards as a person reads them. The seed is the eight sample cards (fixtures/agent-board.json),
// put back before every test.
test.beforeEach(async ({ page }) => {
  resetBoard(mainProject);
  await page.goto('/');
  await waitForSync(page);
});

test('the header and the page title show the board name', async ({ page }) => {
  await expect(page).toHaveTitle('agent-board - Agent Board');
  const header = page.getByRole('banner');
  await expect(header.getByRole('heading', { level: 1 })).toHaveText('Agent Board');
  await expect(header).toContainText('Agent Board');
});

test('three lanes show their names and task counts', async ({ page }) => {
  const counts = { Todo: 3, Doing: 3, Done: 2 } as const;
  for (const [name, count] of Object.entries(counts) as [keyof typeof counts, number][]) {
    const column = lane(page, name);
    await expect(column.getByRole('heading', { level: 2 })).toHaveText(name);
    await expect(column.getByText(String(count), { exact: true })).toBeVisible();
    await expect(cards(page, name)).toHaveCount(count);
  }
  await expect(page.getByRole('region', { name: /^(Backlog|Todo|Doing|Done)$/ })).toHaveCount(4);
});

test('a task shows its ID, owner, title, and update time, and Todo and Doing list the oldest first', async ({ page }) => {
  await expect(card(page, 'Todo', 14)).toHaveAccessibleName('#14 User Prepare the Windows build 10/02 10:08');
  await expect(card(page, 'Todo', 15)).toHaveAccessibleName('#15 AI 0/1 Write the setup guide 10/02 09:25');
  await expect(card(page, 'Done', 8)).toHaveAccessibleName('#8 AI Initialize the board 10/02 09:48');
  await expect(card(page, 'Todo', 14).getByRole('img', { name: 'User' })).toBeVisible();
  await expect(cards(page, 'Todo')).toHaveText([/^#14(?!\d)/, /^#15(?!\d)/, /^#16(?!\d)/]);
});

test('Doing tasks show Idle, Running, or Awaiting answer, and the question is read in a dialog', async ({ page }) => {
  const doing = lane(page, 'Doing');
  await expect(card(page, 'Doing', 11)).toHaveAccessibleName('#11 AI Running 0/1 Implement task moves 10/02 10:42');
  await expect(card(page, 'Doing', 13)).toHaveAccessibleName('#13 AI Idle 0/1 Check the board display 10/02 10:12');
  await expect(card(page, 'Doing', 12)).toHaveAccessibleName(/^#12 AI Awaiting answer 0\/1 Restore a board from JSON /);
  // A pending question is answered in a dialog: the card holds only the button, not the question.
  await expect(doing.getByRole('button', { name: 'Answer the question' })).toHaveCount(1);
  await expect(doing.getByText('Waiting for confirmation on how to replace a board.')).toHaveCount(0);

  // Only Doing cards carry a run state.
  for (const name of ['Todo', 'Done'] as const) {
    await expect(lane(page, name).getByText(/^(Idle|Running|Paused|Awaiting answer)$/)).toHaveCount(0);
  }
});

test('Done lists the newest task first', async ({ page }) => {
  await expect(cards(page, 'Done')).toHaveText([/^#9(?!\d)/, /^#8(?!\d)/]);
});

test('the footer shows the task count and the sync time', async ({ page }) => {
  const footer = page.getByRole('contentinfo');
  await expect(footer).toContainText('8 tasks');
  await expect(footer.getByRole('status')).toHaveText(/^Synced \d{2}:\d{2}$/);

  // The sync time is the browser's clock in its time zone (UTC here). With the clock fixed, the page shows that
  // instant, so the expectation holds at any time of day.
  await pinClock(page, fixedInstant);
  await page.reload();
  await expect(footer.getByRole('status')).toHaveText('Synced 09:41');
});
