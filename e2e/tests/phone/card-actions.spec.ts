import { notice } from '../../helpers/board-ui';
import { expect, finger, holdAndSwipe, laneTab, shownLane, swipeCard, swipeOver, test, tile } from '../../helpers/phone';
import { settledBox } from '../../helpers/ui';

// What a person does to one card on the phone screen: press and hold it to choose it, slide it sideways to show the
// lanes it can go to and the archive, and press a tile. Every result is also read back from the shared files through
// the CLI. Each test has a data area and a serve of its own with only the cards it seeds.
test.use({ viewport: { width: 375, height: 812 }, hasTouch: true });

test('a held Todo card slides open and moves to Doing at once, with no dialog; a card nobody held only switches lanes', async ({ page, phone }) => {
  const ids = await phone.seed([
    { title: 'Move forward', lane: 'todo' },
    { title: 'Move bystander', lane: 'todo' },
    { title: 'Move finish', lane: 'doing' },
  ]);
  await phone.open(page, 'Todo');

  // An unselected card only switches lanes: nothing opens, and no confirmation appears.
  await swipeOver(page, swipeCard(page, 'Move forward'), -1);
  await expect(laneTab(page, 'Doing 1', true)).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await laneTab(page, 'Todo 2').tap();
  await expect(laneTab(page, 'Todo 2', true)).toBeVisible();

  // The long press chooses the card, the left swipe shows the lane to its right and the archive.
  const forward = swipeCard(page, 'Move forward');
  await holdAndSwipe(page, forward, -1);
  await expect(forward).toHaveAttribute('data-revealed', 'right');
  await expect(tile(page, /^Move #\d+ to Doing$/)).toBeVisible();
  await expect(tile(page, /^Archive #\d+$/)).toBeVisible();
  await expect(tile(page, /^Move #\d+ to Todo$/)).toHaveCount(0);
  await expect(tile(page, /^Move #\d+ to Done$/)).toHaveCount(0);
  // The move is made at once: no dialog asks, and the file changes.
  await tile(page, /^Move #\d+ to Doing$/).tap();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect.poll(() => phone.show(ids['Move forward']).taskStatus).toBe('doing');
  // The saved move stays on screen: the counts follow it, and the card nobody touched is where it was.
  await expect(laneTab(page, 'Todo 1')).toBeVisible();
  await expect(laneTab(page, 'Doing 2')).toBeVisible();
  expect(phone.show(ids['Move bystander']).taskStatus).toBe('todo');
});

test('a held Doing card slides left to Done', async ({ page, phone }) => {
  const ids = await phone.seed([
    { title: 'Move finish', lane: 'doing' },
    { title: 'Move other', lane: 'doing' },
  ]);
  await phone.open(page);
  const finish = swipeCard(page, 'Move finish');
  await holdAndSwipe(page, finish, -1);
  await expect(finish).toHaveAttribute('data-revealed', 'right');
  await tile(page, /^Move #\d+ to Done$/).tap();
  await expect.poll(() => phone.show(ids['Move finish']).taskStatus).toBe('done');
  await expect(laneTab(page, 'Doing 1')).toBeVisible();
  await expect(laneTab(page, 'Done 1')).toBeVisible();
  expect(phone.show(ids['Move other']).taskStatus).toBe('doing');
});

test('a held Doing card slides right and shows only the lane to its left', async ({ page, phone }) => {
  const ids = await phone.seed([{ title: 'Move back', lane: 'doing' }]);
  await phone.open(page);
  const back = swipeCard(page, 'Move back');
  await holdAndSwipe(page, back, 1);
  await expect(back).toHaveAttribute('data-revealed', 'left');
  await expect(tile(page, /^Move #\d+ to Todo$/)).toBeVisible();
  await expect(tile(page, /^Move #\d+ to Done$/)).toHaveCount(0);
  await expect(tile(page, /^Archive #\d+$/)).toHaveCount(0);
  await tile(page, /^Move #\d+ to Todo$/).tap();
  await expect.poll(() => phone.show(ids['Move back']).taskStatus).toBe('todo');
});

test('a held Done card slides right and goes back to Doing', async ({ page, phone }) => {
  const ids = await phone.seed([{ title: 'Move reopen', lane: 'done' }]);
  await phone.open(page, 'Done');
  const reopen = swipeCard(page, 'Move reopen');
  await holdAndSwipe(page, reopen, 1);
  await expect(reopen).toHaveAttribute('data-revealed', 'left');
  await tile(page, /^Move #\d+ to Doing$/).tap();
  await expect.poll(() => phone.show(ids['Move reopen']).taskStatus).toBe('doing');
});

test('a held Todo card nobody started swipes right to the Backlog', async ({ page, phone }) => {
  const ids = await phone.seed([{ title: 'Return plain', lane: 'todo' }]);
  await phone.open(page, 'Todo');
  const plain = swipeCard(page, 'Return plain');
  await holdAndSwipe(page, plain, 1);
  await expect(plain).toHaveAttribute('data-revealed', 'left');
  await tile(page, /^Move #\d+ to Backlog$/).tap();
  await expect.poll(() => phone.show(ids['Return plain']).taskStatus).toBe('backlog');
  await expect(laneTab(page, 'Backlog 1')).toBeVisible();
});

test('a started Todo card is refused its way back to the Backlog, with the reason', async ({ page, phone }) => {
  const ids = await phone.seed([{ title: 'Return started', lane: 'todo' }]);
  phone.cli(['result', 'add', String(ids['Return started']), '--summary=Work began.', '--actor', 'ai']);
  await phone.open(page, 'Todo');
  await holdAndSwipe(page, swipeCard(page, 'Return started'), 1);
  await tile(page, /^Move #\d+ to Backlog$/).tap();
  await expect(notice(page, 'Only a Todo card that has not been started can go back to the Backlog.')).toBeVisible();
  expect(phone.show(ids['Return started']).taskStatus).toBe('todo');
});

// Every single-card lane move is in its target lane before the server answers, and a refusal puts the card back.
test('a Todo to Doing and a Doing to Done move show at once; the files change when the server answers', async ({ page, phone }) => {
  const ids = await phone.seed([
    { title: 'Opt todo', lane: 'todo' },
    { title: 'Opt other', lane: 'todo' },
    { title: 'Opt doing', lane: 'doing' },
  ]);
  await phone.open(page, 'Todo');
  let release: () => void = () => {};
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  await page.route(/\/tasks\/\d+\/move$/, async (route) => {
    await gate;
    await route.continue();
  });
  // Todo -> Doing: the tabs count the card in Doing while the request is held.
  await holdAndSwipe(page, swipeCard(page, 'Opt todo'), -1);
  await tile(page, /^Move #\d+ to Doing$/).tap();
  await expect(laneTab(page, 'Todo 1')).toBeVisible();
  await expect(laneTab(page, 'Doing 2')).toBeVisible();
  expect(phone.show(ids['Opt todo']).taskStatus).toBe('todo');
  // Doing -> Done, while the first request is still open.
  await laneTab(page, 'Doing 2').tap();
  await holdAndSwipe(page, swipeCard(page, 'Opt doing'), -1);
  await tile(page, /^Move #\d+ to Done$/).tap();
  await expect(laneTab(page, 'Doing 1')).toBeVisible();
  await expect(laneTab(page, 'Done 1')).toBeVisible();
  expect(phone.show(ids['Opt doing']).taskStatus).toBe('doing');
  release();
  await expect.poll(() => [phone.show(ids['Opt todo']).taskStatus, phone.show(ids['Opt doing']).taskStatus]).toEqual(['doing', 'done']);
  await expect(laneTab(page, 'Doing 1')).toBeVisible();
  await expect(laneTab(page, 'Done 1')).toBeVisible();
  await expect(notice(page)).toHaveCount(0);
});

test('a refused move puts the card back and the notice says it stayed, until it is tapped', async ({ page, phone }) => {
  const ids = await phone.seed([{ title: 'Opt refused', lane: 'todo' }]);
  await phone.open(page, 'Todo');
  await page.route(/\/tasks\/\d+\/move$/, (route) =>
    route.fulfill({ status: 500, contentType: 'application/json', body: JSON.stringify({ error: { reason: 'The move was refused.' } }) }),
  );
  await holdAndSwipe(page, swipeCard(page, 'Opt refused'), -1);
  await tile(page, /^Move #\d+ to Doing$/).tap();
  await expect(notice(page, 'Could not move the task. It stays where it was.')).toBeVisible();
  await notice(page).getByRole('button', { name: /Tap to dismiss$/ }).tap();
  await expect(notice(page)).toHaveCount(0);
  await expect(laneTab(page, 'Todo 1')).toBeVisible();
  await expect(laneTab(page, 'Doing 0')).toBeVisible();
  expect(phone.show(ids['Opt refused']).taskStatus).toBe('todo');
});

test('swiping a chosen card back, or tapping outside it, closes its buttons without a change', async ({ page, phone }) => {
  const ids = await phone.seed([
    { title: 'Switch todo A', lane: 'todo' },
    { title: 'Switch todo B', lane: 'todo' },
  ]);
  await phone.open(page, 'Todo');
  const card = swipeCard(page, 'Switch todo A');

  // Swipe back.
  await holdAndSwipe(page, card, -1);
  await expect(card).toHaveAttribute('data-revealed', 'right');
  const box = await settledBox(card);
  const y = box.y + box.height / 2;
  // Only far enough to close: a Todo card also has the Backlog tile on its left side.
  await finger(page, { x: box.x + box.width * 0.3, y }, { x: box.x + box.width * 0.65, y });
  await expect(card).not.toHaveAttribute('data-revealed', /.*/);
  await expect(tile(page, /^Archive #\d+$/)).toHaveCount(0);
  await expect(page.getByRole('dialog')).toHaveCount(0);

  // The card is still chosen, so it can open again; a tap outside lets it go and closes it.
  await swipeOver(page, card, -1);
  await expect(card).toHaveAttribute('data-revealed', 'right');
  const other = await settledBox(swipeCard(page, 'Switch todo B'));
  await page.touchscreen.tap(other.x + other.width / 2, other.y + other.height + 30);
  await expect(card).not.toHaveAttribute('data-revealed', /.*/);
  await expect(card).not.toHaveAttribute('data-armed', /.*/);
  await expect(page.getByRole('dialog')).toHaveCount(0);

  expect(phone.show(ids['Switch todo A'])).toMatchObject({ taskStatus: 'todo', archivedAt: null });
  await expect(laneTab(page, 'Todo 2', true)).toBeVisible();
});

test('a chosen card is archived from its left-swipe button after a confirmation', async ({ page, phone }) => {
  const ids = await phone.seed([
    { title: 'Archive target', lane: 'todo' },
    { title: 'Archive kept', lane: 'todo' },
  ]);
  await phone.open(page, 'Todo');
  const target = swipeCard(page, 'Archive target');
  await holdAndSwipe(page, target, -1);
  await expect(target).toHaveAttribute('data-revealed', 'right');
  await tile(page, /^Archive #\d+$/).tap();

  const dialog = page.getByRole('dialog', { name: 'Archive task' });
  await expect(dialog).toContainText('Archive target');
  // Cancel: nothing is archived.
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(dialog).toHaveCount(0);
  expect(phone.show(ids['Archive target']).archivedAt).toBeNull();

  // The tap on Cancel was outside the card, which let it go; hold it and slide it open again.
  await holdAndSwipe(page, target, -1);
  await expect(target).toHaveAttribute('data-revealed', 'right');
  await tile(page, /^Archive #\d+$/).tap();
  await dialog.getByRole('button', { name: 'Archive', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect.poll(() => phone.show(ids['Archive target']).archivedAt).not.toBeNull();
  await expect(shownLane(page).getByRole('article', { name: /Archive target/ })).toHaveCount(0);
  await expect(laneTab(page, 'Todo 1')).toBeVisible();
  expect(phone.show(ids['Archive kept']).archivedAt).toBeNull();
});

// The card's tiles ignore the shared swipe hook: a tile pressed after an earlier swipe back, a cancelled confirmation or
// a re-opened card must still act, and the file must change.
test('a card tile still acts after a swipe back and a cancelled archive, and the file changes', async ({ page, phone }) => {
  const ids = await phone.seed([
    { title: 'Tile target', lane: 'todo' },
    { title: 'Tile bystander', lane: 'todo' },
  ]);
  await phone.open(page, 'Todo');
  const card = swipeCard(page, 'Tile target');
  await holdAndSwipe(page, card, -1);
  await expect(card).toHaveAttribute('data-revealed', 'right');
  // Swipe it closed, then open it again with a plain swipe (the card is still chosen).
  const box = await settledBox(card);
  const y = box.y + box.height / 2;
  await finger(page, { x: box.x + box.width * 0.3, y }, { x: box.x + box.width * 0.65, y });
  await expect(card).not.toHaveAttribute('data-revealed', /.*/);
  await swipeOver(page, card, -1);
  await expect(card).toHaveAttribute('data-revealed', 'right');

  // The Archive tile answers, and cancelling its confirmation changes nothing.
  await tile(page, /^Archive #\d+$/).tap();
  const dialog = page.getByRole('dialog', { name: 'Archive task' });
  await expect(dialog).toContainText('Tile target');
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(dialog).toHaveCount(0);
  expect(phone.show(ids['Tile target'])).toMatchObject({ taskStatus: 'todo', archivedAt: null });

  // After all of that, the Move tile still moves the card.
  await holdAndSwipe(page, card, -1);
  await expect(card).toHaveAttribute('data-revealed', 'right');
  await tile(page, /^Move #\d+ to Doing$/).tap();
  await expect.poll(() => phone.show(ids['Tile target']).taskStatus).toBe('doing');
  expect(phone.show(ids['Tile bystander'])).toMatchObject({ taskStatus: 'todo', archivedAt: null });
  await expect(laneTab(page, 'Todo 1')).toBeVisible();
  await expect(laneTab(page, 'Doing 1')).toBeVisible();
});
