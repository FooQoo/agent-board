import { cards, lane } from '../../helpers/board-ui';
import { listTasks, mainProject, resetBoard } from '../../helpers/cli';
import { expect, test } from '../../helpers/fixtures';
import { waitForSync } from '../../helpers/ui';

// The Done lane's archive button is a selection with every done card picked. These specs press it through to the
// saved result on the PC board (a bar under the lane).
test.beforeEach(async ({ page }) => {
  resetBoard(mainProject);
  await page.goto('/');
  await waitForSync(page);
});

const doneIds = () =>
  listTasks(mainProject)
    .filter((task) => task.taskStatus === 'done' && !(task as { archivedAt?: string | null }).archivedAt)
    .map((task) => task.id);

const BAR = 'Archive the picked completed tasks';

test("the Done lane's archive button picks every done card, and archives only the picked ones", async ({ page }) => {
  const targets = doneIds();
  expect(targets.length).toBeGreaterThanOrEqual(2);
  const [kept, ...archived] = targets;
  const trigger = lane(page, 'Done').getByRole('button', { name: 'Archive completed tasks' });
  await expect(trigger).toBeEnabled();
  await trigger.click();

  // Every done card starts picked, and the bar counts them.
  const bar = page.getByRole('region', { name: BAR });
  await expect(bar).toBeVisible();
  await expect(bar.getByRole('status')).toHaveText(`${targets.length} selected`);
  for (const id of targets) await expect(page.getByRole('checkbox', { name: `Select #${id}` })).toBeChecked();

  // Cancel changes nothing, and pressing the button again picks every card again.
  await bar.getByRole('button', { name: 'Cancel' }).click();
  await expect(bar).toHaveCount(0);
  expect(doneIds()).toEqual(targets);
  await trigger.click();
  await expect(bar.getByRole('status')).toHaveText(`${targets.length} selected`);

  // A click on a card unpicks it; only the picked cards are archived.
  await page.getByRole('checkbox', { name: `Select #${kept}` }).click();
  await expect(bar.getByRole('status')).toHaveText(`${archived.length} selected`);
  await bar.getByRole('button', { name: `Archive (${archived.length})` }).click();
  await expect(bar).toHaveCount(0);
  await expect.poll(doneIds).toEqual([kept]);
  await expect(cards(page, 'Done')).toHaveCount(1);
});

test("the Done lane's archive button cannot archive with nothing picked", async ({ page }) => {
  const targets = doneIds();
  await lane(page, 'Done').getByRole('button', { name: 'Archive completed tasks' }).click();
  const bar = page.getByRole('region', { name: BAR });
  for (const id of targets) await page.getByRole('checkbox', { name: `Select #${id}` }).click();
  await expect(bar.getByRole('button', { name: 'Archive (0)' })).toBeDisabled();
  expect(doneIds()).toEqual(targets);
});
