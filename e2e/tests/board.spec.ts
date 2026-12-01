import { expect, test, type Locator } from '../helpers/fixtures';
import { resetBoard, mainProject } from '../helpers/rap';

// The seed is the eight sample cards; see fixtures/agent-board.json.
test.beforeEach(async ({ page }) => {
  resetBoard(mainProject);
  await page.goto('/');
  await expect(page.getByRole('contentinfo').getByRole('status')).toHaveText(/^Synced/);
});

function lane(page: import('@playwright/test').Page, name: 'Todo' | 'Doing' | 'Done'): Locator {
  return page.getByRole('region', { name });
}

test('the header and the page title show the board name', async ({ page }) => {
  await expect(page).toHaveTitle('agent-board - Remote Agent Project');
  const header = page.getByRole('banner');
  await expect(header.getByRole('heading', { level: 1 })).toHaveText('Remote Agent Project');
  await expect(header).toContainText('Remote Agent Project');
});

test('three lanes show their names and task counts', async ({ page }) => {
  const counts = { Todo: '3', Doing: '3', Done: '2' } as const;
  for (const [name, count] of Object.entries(counts) as [keyof typeof counts, string][]) {
    const column = lane(page, name);
    await expect(column.getByRole('heading', { level: 2 })).toHaveText(name);
    await expect(column.getByText(count, { exact: true })).toBeVisible();
    await expect(column.locator('.lane__cards .card')).toHaveCount(Number(count));
  }
  await expect(page.getByRole('region', { name: /^(Todo|Doing|Done)$/ })).toHaveCount(3);
});

test('a task shows its ID, title, and update time', async ({ page }) => {
  await expect(
    lane(page, 'Todo').getByRole('button', { name: '#14 User Prepare the Windows build 10/02 10:08' }),
  ).toBeVisible();
  await expect(
    lane(page, 'Todo').getByRole('button', { name: '#15 AI 0/1 Write the setup guide 10/02 09:25' }),
  ).toBeVisible();
  await expect(
    lane(page, 'Done').getByRole('button', { name: '#8 AI Initialize the board 10/02 09:48' }),
  ).toBeVisible();
  const task = lane(page, 'Todo').getByRole('button').first();
  const idBounds = await task.locator('.card__id').boundingBox();
  const iconBounds = await task.getByRole('img', { name: 'User' }).boundingBox();
  expect(idBounds).not.toBeNull();
  expect(iconBounds).not.toBeNull();
  expect(iconBounds!.x).toBeGreaterThan(idBounds!.x + idBounds!.width);
  expect(Math.abs(iconBounds!.y + iconBounds!.height / 2 - idBounds!.y - idBounds!.height / 2)).toBeLessThan(1);
  // Todo and Doing are oldest first.
  await expect(lane(page, 'Todo').getByRole('button')).toHaveText([
    /^#14(?!\d)/,
    /^#15(?!\d)/,
    /^#16(?!\d)/,
  ]);
});

test('Doing tasks show Idle, Running, or Awaiting answer, and an awaiting-answer task shows its reason', async ({
  page,
}) => {
  const doing = lane(page, 'Doing');
  await expect(
    doing.getByRole('button', { name: '#11 AI Running 0/1 Implement task moves 10/02 10:42' }),
  ).toBeVisible();
  await expect(
    doing.getByRole('button', { name: '#13 AI Idle 0/1 Check the board display 10/02 10:12' }),
  ).toBeVisible();
  const pending = doing.getByRole('button', { name: /^#12 AI Awaiting answer 0\/1 Restore a board from JSON / });
  await expect(pending).toBeVisible();
  // A pending question is answered in a dialog: its card holds only the button, not the question.
  await expect(pending.locator('..').getByRole('button', { name: 'Answer the question' })).toBeVisible();
  await expect(pending.locator('..')).not.toContainText('Waiting for confirmation on how to replace a board.');

  // Only Doing cards carry a run state.
  for (const name of ['Todo', 'Done'] as const) {
    const column = lane(page, name);
    await expect(column.getByText(/^(Idle|Running|Paused|Awaiting answer)$/)).toHaveCount(0);
  }
});

test('Done lists the newest task first', async ({ page }) => {
  await expect(lane(page, 'Done').locator('.lane__cards').getByRole('button')).toHaveText([/^#9(?!\d)/, /^#8(?!\d)/]);
});

test('the footer shows the task count and the sync time', async ({ page }) => {
  const footer = page.getByRole('contentinfo');
  await expect(footer).toContainText('8 tasks');
  const status = footer.getByRole('status');
  await expect(status).toHaveText(/^Synced \d{2}:\d{2}$/);

  // The sync time is the browser's local time (UTC here), within a minute of now.
  const shown = (await status.innerText()).replace('Synced ', '');
  const [hours, minutes] = shown.split(':').map(Number);
  const now = new Date();
  const diff = Math.abs(hours * 60 + minutes - (now.getUTCHours() * 60 + now.getUTCMinutes()));
  expect(Math.min(diff, 1440 - diff)).toBeLessThanOrEqual(1);
});
