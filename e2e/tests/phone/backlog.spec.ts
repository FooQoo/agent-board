import { notice } from '../../helpers/board-ui';
import { phoneBar } from '../../helpers/answer';
import { expect, finger, holdAndSwipe, laneTab, swipeCard, swipeOver, test, tile, type PhoneBoard } from '../../helpers/phone';
import { settledBox } from '../../helpers/ui';

// The Backlog lane on the phone screen: select cards and send them to Todo, send one card by its tile, the swipe past
// the lane's start, and the selection of an epic as one cell. The PC board's half is in board/backlog.spec.ts and
// epic/move.spec.ts. Each test has a data area and a serve of its own with only the cards it seeds.
test.use({ viewport: { width: 390, height: 844 }, hasTouch: true });

const SEND_BAR = 'Send selected cards';

/** Three plans in the Backlog; the second has an open question. */
async function seedPlans(phone: PhoneBoard) {
  const ids = await phone.seed([
    { title: 'Backlog plan 1', lane: 'backlog' },
    { title: 'Backlog plan 2', lane: 'backlog' },
    { title: 'Backlog plan 3', lane: 'backlog' },
  ]);
  phone.cli([
    'message', 'ask', '--actor', 'ai', '--no-wait', '--kind', 'decision', '--task', String(ids['Backlog plan 2']),
    '--questions-json', JSON.stringify({ questions: [{ body: 'Which release name should the plan use?' }] }),
  ]);
  return ids;
}

for (const width of [767, 390]) {
  test(`the phone screen sends the picked Backlog cards to Todo, after a warning for a card with a question, in a ${width}px window`, async ({ page, phone }) => {
    const ids = await seedPlans(phone);
    const [a, b, c] = [ids['Backlog plan 1'], ids['Backlog plan 2'], ids['Backlog plan 3']];
    await page.setViewportSize({ width, height: 800 });
    await phone.open(page, 'Backlog');
    await expect(laneTab(page, 'Backlog 3')).toBeVisible();
    await expect(page.getByText('Open question')).toBeVisible();
    await page.getByRole('button', { name: 'Select cards' }).click();
    await page.getByRole('checkbox', { name: `Select #${a}` }).click();
    await page.getByRole('checkbox', { name: `Select #${b}` }).click();
    // The selection mode is a short, non-modal bottom drawer holding Cancel and Send; the count is in the send button.
    const bar = page.getByRole('region', { name: SEND_BAR });
    await expect(bar.getByRole('status')).toHaveText('2 selected');
    // The sheet slides up for a moment, and its buttons end above the bottom bar once it has stopped.
    const send = bar.getByRole('button', { name: 'Send to Todo (2)' });
    await expect
      .poll(async () => {
        const [button, dock] = await Promise.all([send.boundingBox(), phoneBar(page).boundingBox()]);
        return (button?.y ?? 9999) + (button?.height ?? 0) <= (dock?.y ?? 0);
      })
      .toBe(true);
    // #b has an open question: the sheet names it, and sending waits for the check.
    await send.click();
    const sheet = page.getByRole('dialog', { name: 'Send to Todo' });
    await expect(sheet.getByRole('alert')).toContainText(`#${b}`);
    await sheet.getByRole('checkbox').check();
    await sheet.getByRole('button', { name: 'Send to Todo' }).click();
    await expect.poll(() => [phone.show(a).taskStatus, phone.show(b).taskStatus, phone.show(c).taskStatus]).toEqual(['todo', 'todo', 'backlog']);
    await expect(laneTab(page, 'Backlog 1')).toBeVisible();
    await expect(bar).toHaveCount(0);
    await expect(notice(page)).toHaveCount(0);
  });
}

test('the phone selection groups the epic in one cell and sends it in one request', async ({ page, phone }) => {
  for (const id of ['MOVE', 'LATER']) phone.cli(['epic', 'add', id, '--name', id, '--actor', 'human']);
  const ids = await phone.seed([
    { title: 'Move plan 1', lane: 'backlog', epic: 'MOVE' },
    { title: 'Move plan 2', lane: 'backlog', epic: 'MOVE' },
    { title: 'Move plan 3', lane: 'backlog', epic: 'MOVE' },
    { title: 'Later plan', lane: 'backlog', epic: 'LATER' },
    { title: 'Loose plan', lane: 'backlog' },
  ]);
  await phone.open(page, 'Backlog');
  await expect(laneTab(page, 'Backlog 5')).toBeVisible();
  await page.getByRole('button', { name: 'Select cards' }).click();
  const cell = page.getByRole('checkbox', { name: 'Select all cards of MOVE' });
  const box = await settledBox(cell);
  expect(box.width).toBeGreaterThanOrEqual(44);
  expect(box.height).toBeGreaterThanOrEqual(44);
  await expect(page.getByRole('checkbox', { name: `Select #${ids['Move plan 1']}` })).toHaveCount(0);
  await cell.click();
  await expect(cell).toBeChecked();
  await expect(page.getByText('3 cards will move (epic MOVE)')).toBeVisible();
  await page.getByRole('region', { name: SEND_BAR }).getByRole('button', { name: 'Send to Todo (3)' }).click();
  await expect
    .poll(() => Object.values(ids).map((id) => phone.show(id).taskStatus))
    .toEqual(['todo', 'todo', 'todo', 'backlog', 'backlog']);
  await expect(notice(page, 'Epic MOVE: 3 cards moved to Todo')).toBeVisible();
});

// A left swipe on a Backlog card shows the Todo tile and the archive, as in the other lanes; the tile sends that one
// card and says nothing when it went.
test('a held Backlog card swipes left to Todo, with no notice, and the cards beside it stay', async ({ page, phone }) => {
  const ids = await phone.seed([
    { title: 'Plan plain', lane: 'backlog' },
    { title: 'Plan bystander', lane: 'backlog' },
  ]);
  await phone.open(page, 'Backlog');
  const plain = swipeCard(page, 'Plan plain');
  await holdAndSwipe(page, plain, -1);
  await expect(plain).toHaveAttribute('data-revealed', 'right');
  // The same swipe offers the archive of this card, and no select tile for several cards.
  await expect(tile(page, /^Archive #\d+/)).toHaveCount(1);
  await expect(page.locator('[data-target="select"]')).toHaveCount(0);
  await tile(page, /^Move #\d+ to Todo$/).tap();
  await expect.poll(() => phone.show(ids['Plan plain']).taskStatus).toBe('todo');
  await expect(laneTab(page, 'Todo 1')).toBeVisible();
  await expect(notice(page)).toHaveCount(0);
  expect(phone.show(ids['Plan bystander']).taskStatus).toBe('backlog');
});

test('a held Backlog card with an open question asks first, and nothing moves until it is confirmed', async ({ page, phone }) => {
  const ids = await phone.seed([{ title: 'Plan asked', lane: 'backlog' }]);
  phone.cli([
    'message', 'ask', '--actor', 'ai', '--no-wait', '--kind', 'decision', '--task', String(ids['Plan asked']),
    '--questions-json', JSON.stringify({ questions: [{ body: 'Which release name should the plan use?' }] }),
  ]);
  await phone.open(page, 'Backlog');
  await expect(page.getByText('Open question')).toBeVisible();
  await holdAndSwipe(page, swipeCard(page, 'Plan asked'), -1);
  await tile(page, /^Move #\d+ to Todo$/).tap();
  const sheet = page.getByRole('dialog', { name: 'Send to Todo' });
  await expect(sheet.getByRole('alert')).toContainText(`#${ids['Plan asked']}`);
  expect(phone.show(ids['Plan asked']).taskStatus).toBe('backlog');
  await sheet.getByRole('checkbox').check();
  await sheet.getByRole('button', { name: 'Send to Todo' }).tap();
  await expect.poll(() => phone.show(ids['Plan asked']).taskStatus).toBe('todo');
  await expect(notice(page)).toHaveCount(0);
});

// The Backlog lane has the Done lane's overscroll gesture, mirrored: a swipe to the right past its start is a shortcut
// for the Select cards button at the foot of the lane. It starts the selection mode with nothing picked, and sends nothing.
test('a swipe to the right past the Backlog lane starts the selection mode with nothing picked', async ({ page, phone }) => {
  const ids = await phone.seed([
    { title: 'Edge plan one', lane: 'backlog' },
    { title: 'Edge plan two', lane: 'backlog' },
    { title: 'Edge plan three', lane: 'backlog' },
  ]);
  await phone.open(page, 'Backlog');
  const drawer = page.getByRole('region', { name: SEND_BAR });
  await expect(drawer).toHaveCount(0);
  await swipeOver(page, swipeCard(page, 'Edge plan one'), 1);
  await expect(drawer).toBeVisible();
  // The mode is on and nothing is picked: the send button waits, as it does after Select cards. Three cards and the
  // one cell of the cards without an epic.
  await expect(page.getByRole('checkbox')).toHaveCount(4);
  for (const checkbox of await page.getByRole('checkbox').all()) await expect(checkbox).not.toBeChecked();
  await expect(drawer.getByRole('status')).toHaveText('0 selected');
  await expect(drawer.getByRole('button', { name: 'Send to Todo (0)' })).toBeDisabled();
  await expect(drawer.getByRole('button', { name: 'Cancel' })).toBeEnabled();
  for (const id of Object.values(ids)) expect(phone.show(id).taskStatus).toBe('backlog');
  // The cards are tapped to pick them, and closing the drawer ends the mode.
  await page.getByRole('checkbox', { name: `Select #${ids['Edge plan two']}` }).tap();
  await expect(drawer.getByRole('button', { name: 'Send to Todo (1)' })).toBeEnabled();
  await drawer.getByRole('button', { name: 'Cancel' }).tap();
  await expect(drawer).toHaveCount(0);
  await expect(page.getByRole('checkbox')).toHaveCount(0);
  // A short swipe does not count.
  const card = await settledBox(swipeCard(page, 'Edge plan one'));
  const y = card.y + card.height / 2;
  await finger(page, { x: card.x + 40, y }, { x: card.x + 90, y });
  await expect(drawer).toHaveCount(0);
});

test('an ordinary swipe to the right on another lane still changes lanes, and the Backlog gesture does not fire', async ({ page, phone }) => {
  await phone.seed([
    { title: 'Edge plan', lane: 'backlog' },
    { title: 'Edge todo', lane: 'todo' },
  ]);
  await phone.open(page, 'Todo');
  await swipeOver(page, swipeCard(page, 'Edge todo'), 1);
  await expect(laneTab(page, /^Backlog/, true)).toBeVisible();
  await expect(page.getByRole('region', { name: SEND_BAR })).toHaveCount(0);
  await expect(page.getByRole('checkbox')).toHaveCount(0);
});

// A swipe-tile move of one Backlog card is a normal lane move, apart from the multi-select: the card is in Todo before
// the server answers, one request goes for that card, and a refusal puts it back and says why.
test('a Backlog card moved by its tile is in Todo before the server answers, with one request for that card', async ({ page, phone }) => {
  const ids = await phone.seed([{ title: 'Instant one', lane: 'backlog' }]);
  await phone.open(page, 'Backlog');
  let release: () => void = () => {};
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  const seen: string[] = [];
  await page.route(/\/tasks\/\d+\/send$/, async (route) => {
    seen.push(route.request().url());
    await gate;
    await route.continue();
  });
  await holdAndSwipe(page, swipeCard(page, 'Instant one'), -1);
  await tile(page, /^Move #\d+ to Todo$/).tap();
  // The request is held, and the tabs already count the card in Todo.
  await expect(laneTab(page, 'Todo 1')).toBeVisible();
  await expect(laneTab(page, 'Backlog 0')).toBeVisible();
  expect(phone.show(ids['Instant one']).taskStatus).toBe('backlog');
  // No selection drawer, no batch: just that card's request.
  await expect(page.getByRole('region', { name: SEND_BAR })).toHaveCount(0);
  release();
  await expect.poll(() => phone.show(ids['Instant one']).taskStatus).toBe('todo');
  expect(seen).toHaveLength(1);
  await expect(notice(page)).toHaveCount(0);
});

test('a refused send puts the Backlog card back and the notice says why', async ({ page, phone }) => {
  const ids = await phone.seed([{ title: 'Instant two', lane: 'backlog' }]);
  await phone.open(page, 'Backlog');
  await page.route(/\/tasks\/\d+\/send$/, (route) =>
    route.fulfill({ status: 409, contentType: 'application/json', body: JSON.stringify({ error: { code: 'conflict', message: 'Refused for the test.' } }) }),
  );
  await holdAndSwipe(page, swipeCard(page, 'Instant two'), -1);
  await tile(page, /^Move #\d+ to Todo$/).tap();
  await expect(notice(page)).toBeVisible();
  await expect(laneTab(page, 'Backlog 1')).toBeVisible();
  expect(phone.show(ids['Instant two']).taskStatus).toBe('backlog');
});

// The selection mode is a short bottom drawer, not a modal; pulling it down, or closing it, ends the mode.
test('the selection sheet picks cards by their checkbox or their body, and a swipe down or Cancel ends the selection', async ({ page, phone }) => {
  const ids = await phone.seed([
    { title: 'Pick one', lane: 'backlog' },
    { title: 'Pick two', lane: 'backlog' },
    { title: 'Pick three', lane: 'backlog' },
  ]);
  await phone.open(page, 'Backlog');
  const sheet = page.getByRole('region', { name: SEND_BAR });
  await expect(sheet).toHaveCount(0);

  await page.getByRole('button', { name: 'Select cards' }).tap();
  await expect(sheet).toBeVisible();
  const [first, second] = [ids['Pick one'], ids['Pick two']];
  await page.getByRole('checkbox', { name: `Select #${first}` }).tap();
  await expect(sheet.getByRole('button', { name: 'Send to Todo (1)' })).toBeVisible();
  await expect(sheet.getByRole('status')).toHaveText('1 selected');
  // The drawer is not modal: a tap on the cards behind it, or on the page around them, keeps it open, and a tap on a
  // card's body toggles that card instead of opening its details. The body has no role of its own.
  await page.locator('.monitor-pick-row__card').filter({ hasText: 'Pick two' }).tap();
  await expect(page.getByRole('checkbox', { name: `Select #${second}` })).toBeChecked();
  await expect(sheet.getByRole('button', { name: 'Send to Todo (2)' })).toBeVisible();
  await page.getByRole('checkbox', { name: `Select #${second}` }).tap();
  await expect(page.getByRole('checkbox', { name: `Select #${second}` })).not.toBeChecked();
  await expect(sheet).toBeVisible();
  await page.getByRole('tablist', { name: 'Lanes' }).tap({ position: { x: 4, y: 4 } });
  await expect(sheet).toBeVisible();
  await expect(sheet.getByRole('button', { name: 'Send to Todo (1)' })).toBeVisible();

  // Pulling the sheet down by its handle ends the mode and clears the picks.
  const handle = await settledBox(sheet.getByRole('button', { name: /swipe down/i }));
  const start = { x: handle.x + handle.width / 2, y: handle.y + handle.height / 2 };
  await finger(page, start, { x: start.x, y: start.y + 220 });
  await expect(sheet).toHaveCount(0);
  await expect(page.getByRole('checkbox')).toHaveCount(0);
  // The drawer may still be sliding away, so tap again until the mode starts.
  await expect(async () => {
    await page.getByRole('button', { name: 'Select cards' }).tap();
    await expect(page.getByRole('checkbox', { name: `Select #${first}` })).toBeVisible({ timeout: 1000 });
  }).toPass({ timeout: 10_000 });
  await expect(page.getByRole('checkbox', { name: `Select #${first}` })).not.toBeChecked();

  // Cancel also ends the mode.
  await page.getByRole('checkbox', { name: `Select #${first}` }).tap();
  await sheet.getByRole('button', { name: 'Cancel' }).tap();
  await expect(sheet).toHaveCount(0);
  await expect(page.getByRole('checkbox')).toHaveCount(0);

  // Send closes the sheet once the cards went, with no notice.
  await page.getByRole('button', { name: 'Select cards' }).tap();
  await page.getByRole('checkbox', { name: `Select #${first}` }).tap();
  await page.getByRole('checkbox', { name: `Select #${second}` }).tap();
  await sheet.getByRole('button', { name: 'Send to Todo (2)' }).tap();
  await expect.poll(() => [phone.show(first).taskStatus, phone.show(second).taskStatus]).toEqual(['todo', 'todo']);
  await expect(sheet).toHaveCount(0);
  await expect(notice(page)).toHaveCount(0);
  expect(phone.show(ids['Pick three']).taskStatus).toBe('backlog');
});
