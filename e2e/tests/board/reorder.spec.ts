import { cardIds, card, cards, dragCardOnto, dragCardToLane, lane, notice } from '../../helpers/board-ui';
import { mainProject, resetBoard } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { waitForSync } from '../../helpers/ui';

// Moving cards on the PC board with the mouse, and on a tablet with a finger. The seed is the eight sample cards
// (fixtures/agent-board.json), put back before every test.
test.beforeEach(async ({ page }) => {
  resetBoard(mainProject);
  await page.goto('/');
  await waitForSync(page);
  await expect(cards(page, 'Todo').first()).toBeVisible();
});

test('dragging a task above another in its lane reorders it and keeps the order after a reload', async ({ page }) => {
  const before = await cardIds(page, 'Todo');
  expect(before.length).toBeGreaterThan(1);
  await dragCardOnto(page, cards(page, 'Todo').last(), cards(page, 'Todo').first(), false);
  const expected = [before[before.length - 1], ...before.slice(0, -1)];
  await expect.poll(() => cardIds(page, 'Todo')).toEqual(expected);
  // A reorder inside a lane opens no dialog.
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await page.reload();
  await waitForSync(page);
  await expect.poll(() => cardIds(page, 'Todo')).toEqual(expected);
});

test('dragging a task to the bottom of its lane reorders it', async ({ page }) => {
  const before = await cardIds(page, 'Todo');
  await dragCardOnto(page, cards(page, 'Todo').first(), cards(page, 'Todo').last(), true);
  await expect.poll(() => cardIds(page, 'Todo')).toEqual([...before.slice(1), before[0]]);
});

test('the Done lane reorders in the order it shows, and keeps it after a reload', async ({ page }) => {
  const before = await cardIds(page, 'Done');
  await dragCardOnto(page, cards(page, 'Done').last(), cards(page, 'Done').first(), false);
  const expected = [before[before.length - 1], ...before.slice(0, -1)];
  await expect.poll(() => cardIds(page, 'Done')).toEqual(expected);
  await page.reload();
  await waitForSync(page);
  await expect.poll(() => cardIds(page, 'Done')).toEqual(expected);
});

test('dropping a task on another lane moves it to that lane and does not reorder', async ({ page }) => {
  const todo = await cardIds(page, 'Todo');
  await dragCardToLane(page, cards(page, 'Todo').first(), lane(page, 'Doing'));
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect.poll(() => cardIds(page, 'Todo')).toEqual(todo.slice(1));
  await expect.poll(async () => (await cardIds(page, 'Doing')).includes(todo[0])).toBe(true);
  await expect(notice(page)).toHaveCount(0);
});

test.describe('with a finger on a tablet', () => {
  // A tablet held in landscape, with a finger instead of a mouse.
  test.use({ viewport: { width: 1180, height: 820 }, hasTouch: true });

  async function swipe(page: Page, from: { x: number; y: number }, to: { x: number; y: number }) {
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [from] });
    // No pause: a finger that presses and moves at once must drag from the grip.
    for (let i = 1; i <= 12; i += 1) {
      const x = from.x + ((to.x - from.x) * i) / 12;
      const y = from.y + ((to.y - from.y) * i) / 12;
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x, y }] });
    }
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  }

  test('a finger on the grip drags a card to another lane at once', async ({ page }) => {
    // The grip is the card's own drag handle; it has no name of its own, so it is found by its class.
    const grip = card(page, 'Todo', 16).locator('.card__grip');
    const g = await grip.boundingBox();
    const target = await lane(page, 'Doing').boundingBox();
    if (!g || !target) throw new Error('Could not measure the grip and the lane.');
    await swipe(page, { x: g.x + g.width / 2, y: g.y + g.height / 2 }, { x: target.x + 100, y: target.y + 100 });
    // The drag reaching the other lane moves the card at once, with no dialog.
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(card(page, 'Doing', 16)).toBeVisible();
    await expect(card(page, 'Todo', 16)).toHaveCount(0);
  });
});
