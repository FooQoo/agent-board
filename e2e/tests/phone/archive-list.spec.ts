import { phoneBar } from '../../helpers/board-ui';
import { expect, finger, swipeOver, test, type PhoneBoard } from '../../helpers/phone';
import { settledBox } from '../../helpers/ui';

// The phone's Archive drawer: the newest archived task first, and the Restore tile. The archive is filled the way a
// person fills it, through the Done lane's selection. Each test has a data area and a serve of its own.
test.use({ viewport: { width: 375, height: 812 }, hasTouch: true });

/** Seed the done cards, archive them all from the Done lane, and wait until the files say so. */
async function archiveAll(page: import('@playwright/test').Page, phone: PhoneBoard, titles: string[]): Promise<Record<string, number>> {
  const ids = await phone.seed(titles.map((title) => ({ title, lane: 'done' as const })));
  await phone.open(page, 'Done');
  await page.getByRole('button', { name: 'Select and archive' }).tap();
  await page
    .getByRole('region', { name: 'Archive the picked completed tasks' })
    .getByRole('button', { name: `Archive (${titles.length})` })
    .click();
  for (const title of titles) await expect.poll(() => phone.show(ids[title]).archivedAt).not.toBeNull();
  return ids;
}

const openArchive = async (page: import('@playwright/test').Page) => {
  await phoneBar(page).getByRole('button', { name: 'Archived tasks' }).tap();
  const list = page.getByRole('dialog', { name: 'Archived tasks' });
  await expect(list).toBeVisible();
  return list;
};

// The drawer lists the newest archive first, whatever order the server's list arrives in.
test('the Archive drawer lists the newest archived task first', async ({ page, phone }) => {
  const ids = await archiveAll(page, phone, ['Order one', 'Order two', 'Order three']);
  const [one, two, three] = [ids['Order one'], ids['Order two'], ids['Order three']];

  // Hand the drawer the archive in a scrambled order with spread-out archive times.
  await page.route('**/api/projects/*/archive?*', async (route) => {
    const response = await route.fetch();
    const body = await response.json();
    const times = new Map([
      [one, '2026-10-02T09:00:00Z'],
      [two, '2026-10-03T09:00:00Z'],
      [three, '2026-10-01T09:00:00Z'],
    ]);
    body.tasks = body.tasks
      .map((task: { id: number }) => ({ ...task, archivedAt: times.get(task.id) }))
      .sort((a: { id: number }, b: { id: number }) => a.id - b.id);
    await route.fulfill({ response, json: body });
  });
  const list = await openArchive(page);
  // The rows are the swipe wrappers of the drawer; they carry the task's ID and have no role of their own.
  await expect(list.locator('[data-swipe-card]')).toHaveCount(3);
  const shownIds = await list
    .locator('[data-archive-row]')
    .evaluateAll((nodes) => nodes.map((node) => Number(node.getAttribute('data-archive-row'))));
  expect(shownIds).toEqual([two, one, three]);
});

// The Restore tile is also a swipe action, pressed here after a short swipe and a swipe back, and the restored task
// is read back from the files.
test('the Restore tile restores the task after a swipe open and a swipe back', async ({ page, phone }) => {
  const ids = await archiveAll(page, phone, ['Restore one', 'Restore two']);
  const list = await openArchive(page);
  const row = list.locator('[data-swipe-card]').filter({ hasText: 'Restore one' });
  await expect(row).toBeVisible();

  // A short swipe already opens the narrow Restore tile; a swipe back closes it, and a full swipe opens it again.
  const box = await settledBox(row);
  const y = box.y + box.height / 2;
  await finger(page, { x: box.x + box.width * 0.6, y }, { x: box.x + box.width * 0.6 - 40, y });
  await expect(row).toHaveAttribute('data-revealed', 'right');
  await finger(page, { x: box.x + box.width * 0.3, y }, { x: box.x + box.width * 0.9, y });
  await expect(row).not.toHaveAttribute('data-revealed', /.*/);
  await swipeOver(page, row, -1);
  await expect(row).toHaveAttribute('data-revealed', 'right');

  await row.getByRole('button', { name: /^Restore #\d+$/ }).tap();
  await expect.poll(() => phone.show(ids['Restore one']).archivedAt).toBeNull();
  expect(phone.show(ids['Restore one']).taskStatus).toBe('done');
  expect(phone.show(ids['Restore two']).archivedAt).not.toBeNull();
  await expect(list.locator('[data-swipe-card]').filter({ hasText: 'Restore one' })).toHaveCount(0);
  await expect(list.locator('[data-swipe-card]').filter({ hasText: 'Restore two' })).toHaveCount(1);
});
