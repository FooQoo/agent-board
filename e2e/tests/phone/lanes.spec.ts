import { expect, finger, laneTab, shownLane, swipeCard, swipeOver, test } from '../../helpers/phone';
import { settledBox } from '../../helpers/ui';

// The phone screen's lanes: one lane on screen, the lane tabs, a horizontal swipe between lanes, a vertical scroll that
// switches nothing, the Done lane's overscroll gesture, and the pull down to refresh. Each test has a data area and a
// serve of its own with only the cards it seeds, driven with a finger on a touch screen.
test.use({ viewport: { width: 375, height: 812 }, hasTouch: true });

const switchCards = [
  { title: 'Switch todo A', lane: 'todo' },
  { title: 'Switch todo B', lane: 'todo' },
  { title: 'Switch doing', lane: 'doing' },
  { title: 'Switch done', lane: 'done' },
] as const;

test('the phone board opens on the Doing lane, and a tap on another tab still switches', async ({ page, phone }) => {
  await phone.seed([...switchCards]);
  await phone.open(page);
  await expect(laneTab(page, 'Doing 1', true)).toBeVisible();
  await expect(laneTab(page, 'Todo 2', false)).toBeVisible();
  await expect(shownLane(page).getByRole('article')).toHaveCount(1);
  await expect(shownLane(page).getByRole('article', { name: /Switch doing/ })).toBeVisible();
  await laneTab(page, 'Done 1').tap();
  await expect(laneTab(page, 'Done 1', true)).toBeVisible();
  await expect(shownLane(page).getByRole('article', { name: /Switch done/ })).toBeVisible();
  await laneTab(page, 'Doing 1').tap();
  await expect(laneTab(page, 'Doing 1', true)).toBeVisible();
  await laneTab(page, 'Todo 2').tap();
  await expect(laneTab(page, 'Todo 2', true)).toBeVisible();
  await expect(shownLane(page).getByRole('article', { name: /Switch todo A/ })).toBeVisible();
});

test('a swipe to the left, even one that starts on a card, moves on to the next lane and slides no card', async ({ page, phone }) => {
  await phone.seed([...switchCards]);
  await phone.open(page, 'Todo');
  // One lane is on screen, and the other two are inert.
  await expect(shownLane(page)).toHaveCount(1);
  await expect(shownLane(page).getByRole('article')).toHaveCount(2);

  // A swipe that starts over a card that was not held moves the lanes.
  await swipeOver(page, swipeCard(page, 'Switch todo A'), -1);
  await expect(laneTab(page, 'Doing 1', true)).toBeVisible();
  await expect(shownLane(page).getByRole('article')).toHaveCount(1);
  await expect(shownLane(page).getByRole('article', { name: /Switch doing/ })).toBeVisible();
  await expect(page.locator('[data-swipe-card][data-revealed]')).toHaveCount(0);

  await swipeOver(page, swipeCard(page, 'Switch doing'), -1);
  await expect(laneTab(page, 'Done 1', true)).toBeVisible();
  await expect(page.getByRole('article', { name: /Switch done/ })).toBeVisible();
});

test('a swipe to the right, across the cards, goes back through the lanes', async ({ page, phone }) => {
  await phone.seed([...switchCards]);
  await phone.open(page, 'Done');
  await swipeOver(page, swipeCard(page, 'Switch done'), 1);
  await expect(laneTab(page, 'Doing 1', true)).toBeVisible();
  await swipeOver(page, swipeCard(page, 'Switch doing'), 1);
  await expect(laneTab(page, 'Todo 2', true)).toBeVisible();
  await expect(shownLane(page).getByRole('article', { name: /Switch todo B/ })).toBeVisible();
});

test('a swipe further left past the Done lane starts the archive selection, and Cancel leaves the lane as it was', async ({ page, phone }) => {
  await phone.seed([...switchCards]);
  await phone.open(page, 'Done');
  await swipeOver(page, swipeCard(page, 'Switch done'), -1);
  const bulk = page.getByRole('region', { name: 'Archive the picked completed tasks' });
  await expect(bulk).toBeVisible();
  await bulk.getByRole('button', { name: 'Cancel' }).click();
  await expect(bulk).toHaveCount(0);
  await expect(laneTab(page, 'Done 1', true)).toBeVisible();
  // The button after the last done card starts the same selection.
  await expect(page.getByRole('button', { name: 'Select and archive' })).toBeEnabled();
});

test('a vertical scroll over the cards scrolls the lane and does not switch lanes', async ({ page, phone }) => {
  await phone.seed(Array.from({ length: 12 }, (_, i) => ({ title: `Scroll card ${i + 1}`, lane: 'todo' as const })));
  await phone.open(page, 'Todo');
  await expect(laneTab(page, 'Todo 12', true)).toBeVisible();
  // The lane's scroller has no role or name; it is the one scrollable box inside the lane on screen.
  const scroller = shownLane(page).locator('.monitor-lane__scroll');
  const lane = await settledBox(scroller);
  const x = lane.x + lane.width / 2;
  const top = lane.y + lane.height - 40;
  const before = await scroller.evaluate((el) => el.scrollTop);
  // Slightly diagonal, as a real thumb is, but clearly more vertical than horizontal.
  await finger(page, { x: x + 10, y: top }, { x: x - 10, y: lane.y + 40 });
  await expect.poll(() => scroller.evaluate((el) => el.scrollTop)).toBeGreaterThan(before);
  await expect(laneTab(page, 'Todo 12', true)).toBeVisible();
});

test('pulling a lane down from its top refreshes the board, a short pull does not, and no refresh button is left', async ({ page, phone }) => {
  await phone.seed([{ title: 'Quiet todo', lane: 'todo' }]);
  await phone.open(page, 'Todo');
  await expect(page.getByRole('button', { name: 'Refresh' })).toHaveCount(0);
  const summaries: string[] = [];
  let markerSeen = false;
  page.on('request', (request) => {
    if (/\/api\/projects\/[^/]+\/summary/.test(request.url())) summaries.push(request.url());
    if (request.url().includes('pull-marker')) markerSeen = true;
  });
  const box = await settledBox(swipeCard(page, 'Quiet todo'));
  const from = { x: box.x + box.width / 2, y: box.y + box.height / 2 };

  // A short pull shows the hint at most and refreshes nothing. A refresh starts when the finger lifts: the page sends
  // a marker request after the gesture has ended, and requests are reported in order, so once the marker is seen, a
  // refresh of the short pull would have been seen before it.
  // The fresh serve may still send the page one late update of its own, which also reads the Summary; such a stray
  // read is not the pull's, so the short pull is tried again until a window passes without one. A short pull that
  // refreshed would refresh every time and still fail.
  await expect(async () => {
    summaries.length = 0;
    markerSeen = false;
    await finger(page, from, { x: from.x, y: from.y + 40 });
    await page.evaluate(() => fetch('/pull-marker').catch(() => undefined));
    await expect.poll(() => markerSeen).toBe(true);
    expect(summaries).toHaveLength(0);
  }).toPass({ timeout: 20_000 });

  // A long pull releases into a refresh: the board asks for its Summary again.
  await finger(page, from, { x: from.x, y: from.y + 140 });
  await expect.poll(() => summaries.length).toBeGreaterThan(0);
  await expect(laneTab(page, 'Todo 1', true)).toBeVisible();
});
