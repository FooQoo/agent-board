import { phoneBar } from '../../helpers/board-ui';
import { expect, finger, laneTab, shownLane, swipeCard, swipeOver, test, type PhoneBoard } from '../../helpers/phone';
import { settledBox } from '../../helpers/ui';

// The Done lane's archive selection on the phone screen: the button after the last done card, the left swipe past the
// lane, and the drawer that archives the picked cards. The PC board's half is in board/bulk-archive.spec.ts. Each test
// has a data area and a serve of its own with only the cards it seeds.
test.use({ viewport: { width: 390, height: 844 }, hasTouch: true });

const BAR = 'Archive the picked completed tasks';

/** Three done cards and a Todo card. */
const seedDone = (phone: PhoneBoard) =>
  phone.seed([
    { title: 'Bulk todo', lane: 'todo' },
    { title: 'Bulk done one', lane: 'done' },
    { title: 'Bulk done two', lane: 'done' },
    { title: 'Bulk done three', lane: 'done' },
  ]);

test("the Done lane's button picks every done card, and the drawer archives only the picked ones", async ({ page, phone }) => {
  const ids = await seedDone(phone);
  const done = [ids['Bulk done one'], ids['Bulk done two'], ids['Bulk done three']];
  await phone.open(page, 'Done');
  const trigger = page.getByRole('button', { name: 'Select and archive' });
  await expect(trigger).toBeEnabled();
  // The button ends the list, so the cards keep their place.
  const last = await settledBox(swipeCard(page, 'Bulk done one'));
  expect((await settledBox(trigger)).y).toBeGreaterThanOrEqual(last.y + last.height);
  await trigger.tap();

  const drawer = page.getByRole('region', { name: BAR });
  await expect(drawer.getByRole('status')).toHaveText('3 selected');
  // The drawer does not dim the cards, and its buttons end above the bottom bar once it has stopped sliding up.
  await expect(page.locator("[data-slot='drawer-overlay']")).toHaveCount(0);
  const archive = drawer.getByRole('button', { name: 'Archive (3)' });
  await expect
    .poll(async () => {
      const [button, dock] = await Promise.all([archive.boundingBox(), phoneBar(page).boundingBox()]);
      return (button?.y ?? 9999) + (button?.height ?? 0) <= (dock?.y ?? 0);
    })
    .toBe(true);

  // Escape (pressed inside the drawer) ends the mode and changes nothing.
  await drawer.getByRole('button', { name: 'Cancel' }).focus();
  await page.keyboard.press('Escape');
  await expect(drawer).toHaveCount(0);
  for (const id of done) expect(phone.show(id).archivedAt).toBeNull();

  // Pick again, unpick one card, and archive the rest.
  await trigger.tap();
  await page.getByRole('checkbox', { name: `Select #${done[0]}` }).tap();
  await expect(drawer.getByRole('status')).toHaveText('2 selected');
  await drawer.getByRole('button', { name: 'Archive (2)' }).tap();
  await expect(drawer).toHaveCount(0);
  await expect.poll(() => done.map((id) => phone.show(id).archivedAt !== null)).toEqual([false, true, true]);
  // Only the done cards went, and the saved result stays on screen.
  expect(phone.show(ids['Bulk todo'])).toMatchObject({ taskStatus: 'todo', archivedAt: null });
  await expect(laneTab(page, 'Done 1', true)).toBeVisible();
  await expect(laneTab(page, 'Todo 1')).toBeVisible();
});

test('archiving every done card empties the lane, and the button is gone', async ({ page, phone }) => {
  const ids = await seedDone(phone);
  await phone.open(page, 'Done');
  const trigger = page.getByRole('button', { name: 'Select and archive' });
  await trigger.tap();
  const drawer = page.getByRole('region', { name: BAR });
  await drawer.getByRole('button', { name: 'Archive (3)' }).tap();
  await expect(drawer).toHaveCount(0);
  for (const title of ['Bulk done one', 'Bulk done two', 'Bulk done three'])
    await expect.poll(() => phone.show(ids[title]).archivedAt).not.toBeNull();
  await expect(laneTab(page, 'Done 0', true)).toBeVisible();
  await expect(laneTab(page, 'Todo 1')).toBeVisible();
  await expect(shownLane(page).getByRole('article')).toHaveCount(0);
  await expect(trigger).toHaveCount(0);
});

test('the archive button is not offered while the Done lane is empty', async ({ page, phone }) => {
  await phone.seed([{ title: 'Quiet todo', lane: 'todo' }]);
  await phone.open(page, 'Done');
  await expect(laneTab(page, 'Done 0', true)).toBeVisible();
  await expect(page.getByRole('button', { name: 'Select and archive' })).toHaveCount(0);
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

// A swipe on the Done lane that opens nothing (too short, or a cancelled confirmation) must not swallow the next tap on
// the button.
test('the archive button still works after a short swipe and a cancelled swipe on the Done lane', async ({ page, phone }) => {
  const ids = await phone.seed([
    { title: 'After swipe one', lane: 'done' },
    { title: 'After swipe two', lane: 'done' },
  ]);
  await phone.open(page, 'Done');
  const bulk = page.getByRole('button', { name: 'Select and archive' });
  await expect(bulk).toBeEnabled();
  // A swipe left that is too short to open the selection springs back and opens nothing.
  const box = await settledBox(swipeCard(page, 'After swipe one'));
  const y = box.y + box.height / 2;
  await finger(page, { x: box.x + box.width * 0.6, y }, { x: box.x + box.width * 0.6 - 40, y });
  const drawer = page.getByRole('region', { name: BAR });
  await expect(drawer).toHaveCount(0);
  await expect(laneTab(page, 'Done 2', true)).toBeVisible();

  await bulk.tap();
  await expect(drawer.getByRole('status')).toHaveText('2 selected');
  // Cancel, swipe far enough to open it again, cancel, and the button must still answer.
  await drawer.getByRole('button', { name: 'Cancel' }).click();
  await expect(drawer).toHaveCount(0);
  await swipeOver(page, swipeCard(page, 'After swipe one'), -1);
  await expect(drawer).toBeVisible();
  await drawer.getByRole('button', { name: 'Cancel' }).click();
  await expect(drawer).toHaveCount(0);
  for (const id of Object.values(ids)) expect(phone.show(id).archivedAt).toBeNull();

  await bulk.tap();
  await drawer.getByRole('button', { name: 'Archive (2)' }).click();
  await expect(drawer).toHaveCount(0);
  for (const id of Object.values(ids)) await expect.poll(() => phone.show(id).archivedAt).not.toBeNull();
  await expect(laneTab(page, 'Done 0', true)).toBeVisible();
  await expect(bulk).toHaveCount(0);
});
