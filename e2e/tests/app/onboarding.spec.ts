import { ensureProject, projectId } from '../../helpers/cli';
import { expect, test, type OwnServe, type Page } from '../../helpers/own-serve';
import { setPreferences } from '../../helpers/preferences';
import { openHeaderItem, waitForSync } from '../../helpers/ui';

// The first-run guide runs in the browser: the request, the plan and the cards are drawn over the board and never
// written to it, and the server only keeps whether the guide has been seen. Every test has a data area and a serve of
// its own with the guide not yet seen (helpers/own-serve.ts), so no test depends on the guide state of another and
// none waits for a serve that a test before it started or stopped.

const PROJECT = 'guide';
test.use({ guide: 'unseen' });

/** The guide's project, made in the test's own area, and the address of its board. */
function boardPath(serve: OwnServe): string {
  ensureProject(PROJECT, serve.home);
  return `/?project=${projectId(PROJECT, serve.home)}`;
}

async function guideStatus(serve: OwnServe): Promise<string> {
  const response = await fetch(`${serve.url}api/onboarding`);
  return ((await response.json()) as { status: string }).status;
}

/** The titles of the open cards the server holds for the project. */
async function serverTitles(serve: OwnServe): Promise<string[]> {
  const response = await fetch(`${serve.url}api/projects/${projectId(PROJECT, serve.home)}/summary`);
  const body = (await response.json()) as { tasks: { title: string }[] };
  return body.tasks.map((task) => task.title);
}

/** The board's own cards (not the spotlight's copies) with the plan's first title. */
function boardSamples(page: Page) {
  // The spotlight shows copies of the cards over the board, so the board's cards are told apart by the main area.
  // They have no name of their own that separates them from the copies.
  return page.locator('main .card').filter({ hasText: "Gather this month's numbers" });
}

/** Sends the sample request from the Ask AI box the guide opens by itself. */
async function sendRequest(page: Page) {
  const ask = page.getByRole('dialog', { name: 'Ask AI' });
  await expect(ask.getByRole('textbox')).toHaveValue(/monthly report/);
  // The same "Card" control as the real screen offers the sample cards, and picking one only names it.
  await ask.getByRole('button', { name: 'Card' }).click();
  await page.getByRole('button', { name: /Write the summary/ }).click();
  // The chosen card shows on its row above the toolbar (a phone also keeps a folded copy, hidden).
  await expect(ask.getByText(/Write the summary/).filter({ visible: true })).toBeVisible();
  await ask.getByRole('button', { name: 'Send request' }).click();
}

/** Walks the guide from the sent request to its last step, answering in the sample answer form. */
async function walkToComplete(page: Page, answer: (page: Page) => ReturnType<Page['getByRole']>) {
  await sendRequest(page);
  await expect(page.getByText('Guide 2 / 5')).toBeVisible();
  await expect(page.getByText('The agent made a plan')).toBeVisible();
  await page.getByRole('button', { name: 'Next' }).click();

  await expect(page.getByText('Guide 3 / 5')).toBeVisible();
  await expect(page.getByText('Waiting for you', { exact: true })).toBeVisible();
  const stage = page.getByRole('dialog', { name: 'Guide' });
  await stage.getByRole('button', { name: 'Answer the question' }).click();
  const form = answer(page);
  await form.getByLabel('This month only').check();
  await form.getByRole('button', { name: 'Send answer', exact: true }).click();

  await expect(page.getByText('Guide 4 / 5')).toBeVisible();
  await page.getByRole('button', { name: 'Next' }).click({ timeout: 15_000 });
  await expect(page.getByText('Guide 5 / 5')).toBeVisible();
  await expect(page.getByText('The cards moved to Done')).toBeVisible();
  await page.getByRole('button', { name: 'Next' }).click();
  await expect(page.getByText('You have completed the guide')).toBeVisible();
}

const dialogWithNote = (page: Page) =>
  page.getByRole('dialog').filter({ has: page.getByRole('textbox', { name: 'Note' }) });

test('OB-01: the guide takes the request and the answer, plays the plan, and leaves the board alone', async ({ page, ownServe }) => {
  await page.goto(boardPath(ownServe));

  await expect(page.getByText('Try Agent Board')).toBeVisible();
  await page.getByRole('button', { name: 'Start guide' }).click();
  await expect(page.getByText('Guide 1 / 5')).toBeVisible();
  await expect(page.getByRole('dialog', { name: 'Ask AI' })).toBeVisible();
  // The plan is the guide's own: the board and the server have none of it.
  await expect(boardSamples(page)).toHaveCount(0);

  await walkToComplete(page, dialogWithNote);
  await page.getByRole('button', { name: 'Finish and get started' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await expect.poll(() => guideStatus(ownServe)).toBe('completed');
  expect(await serverTitles(ownServe)).toEqual([]);
  await page.reload();
  await expect(page.getByText('Try Agent Board')).toBeHidden();
});

test('OB-02: skipping records it and the guide is not shown again', async ({ page, ownServe }) => {
  await page.goto(boardPath(ownServe));
  await expect(page.getByText('Try Agent Board')).toBeVisible();
  await page.getByRole('button', { name: 'Skip' }).click();
  await expect(page.getByText('Try Agent Board')).toBeHidden();
  await expect.poll(() => guideStatus(ownServe)).toBe('skipped');

  await page.reload();
  await expect(page.getByText('Try Agent Board')).toBeHidden();
});

test('OB-03: ending an offered guide early records a skip', async ({ page, ownServe }) => {
  await page.goto(boardPath(ownServe));
  await page.getByRole('button', { name: 'Start guide' }).click();
  await sendRequest(page);
  await expect(page.getByText('Guide 2 / 5')).toBeVisible();

  await page.getByRole('button', { name: 'End guide' }).click();
  await expect(page.getByText('Guide 2 / 5')).toBeHidden();
  await expect.poll(() => guideStatus(ownServe)).toBe('skipped');
  expect(await serverTitles(ownServe)).toEqual([]);
});

// The guide is already skipped, so the board opens without it and the settings can show it again.
test.describe('a skipped guide', () => {
  test.use({ guide: 'skipped' });

  test('OB-04: the settings show the tutorial again, and ending a replay records nothing', async ({ page, ownServe }) => {
    await page.goto(boardPath(ownServe));
    await waitForSync(page);
    await expect(page.getByText('Try Agent Board')).toBeHidden();

    await openHeaderItem(page, 'Settings');
    await page.getByRole('button', { name: 'Try it' }).click();
    await expect(page.getByText('Try Agent Board')).toBeVisible();

    await page.getByRole('button', { name: 'Start guide' }).click();
    await expect(page.getByText('Guide 1 / 5')).toBeVisible();
    // The Ask AI box has the screen at the first step, so end the guide from the next one.
    await sendRequest(page);
    await expect(page.getByText('Guide 2 / 5')).toBeVisible();
    await page.getByRole('button', { name: 'End guide' }).click();

    await expect(page.getByText('Guide 2 / 5')).toBeHidden();
    expect(await guideStatus(ownServe)).toBe('skipped');
    expect(await serverTitles(ownServe)).toEqual([]);
  });
});

test('OB-05: a second tab can show the guide at the same time', async ({ page, context, ownServe }) => {
  await page.goto(boardPath(ownServe));
  await expect(page.getByText('Try Agent Board')).toBeVisible();

  const other = await context.newPage();
  await other.goto(boardPath(ownServe));
  await expect(other.getByText('Try Agent Board')).toBeVisible();
  await other.getByRole('button', { name: 'Start guide' }).click();
  await expect(other.getByText('Guide 1 / 5')).toBeVisible();
  await expect(page.getByText('Try Agent Board')).toBeVisible();
});

const PHONE = { width: 390, height: 844 };

test('OB-06: at phone width the guide runs to the end, with the answer given in the sheet', async ({ page, ownServe }) => {
  await page.setViewportSize(PHONE);
  await page.goto(boardPath(ownServe));

  await expect(page.getByText('Try Agent Board')).toBeVisible();
  await page.getByRole('button', { name: 'Start guide' }).click();
  await expect(page.getByText('Guide 1 / 5')).toBeVisible();
  await sendRequest(page);
  await expect(page.getByText('Guide 2 / 5')).toBeVisible();
  await page.getByRole('button', { name: 'Next' }).click();

  await expect(page.getByText('Guide 3 / 5')).toBeVisible();
  const stage = page.getByRole('dialog', { name: 'Guide' });
  await stage.getByRole('button', { name: 'Answer the question' }).click();
  // While the sheet is open the explanation is a strip: its title and body are gone.
  // The strip has no name of its own: it is the guide's explanation folded while a sheet is open.
  await expect(page.locator('.onboarding-panel--compact')).toBeVisible();
  const sheet = dialogWithNote(page);
  await sheet.getByLabel('This month only').check();
  await sheet.getByRole('button', { name: 'Send answer', exact: true }).click();

  await expect(page.getByText('Guide 4 / 5')).toBeVisible();
  await expect(page.locator('.onboarding-panel--compact')).toHaveCount(0);
  await page.getByRole('button', { name: 'Next' }).click({ timeout: 15_000 });
  await expect(page.getByText('Guide 5 / 5')).toBeVisible();
  await page.getByRole('button', { name: 'Next' }).click();
  await expect(page.getByText('You have completed the guide')).toBeVisible();
  await page.getByRole('button', { name: 'Finish and get started' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await expect.poll(() => guideStatus(ownServe)).toBe('completed');
});

/** What the guide's explanation covers on the phone: the bottom bar and any open sheet it overlaps. */
async function panelOverlaps(page: Page): Promise<string[]> {
  // Measure once the sheets have stopped sliding, so a sheet on its way up is not taken for clear.
  await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== 'running'));
  return page.evaluate(() => {
    const panel = document.querySelector('.onboarding-panel');
    if (!panel) return ['no panel'];
    const p = panel.getBoundingClientRect();
    const covered = (other: Element) => {
      const o = other.getBoundingClientRect();
      return o.height > 0 && p.bottom > o.top + 0.5 && p.top < o.bottom - 0.5;
    };
    const hits: string[] = [];
    const nav = document.querySelector('.phone-nav');
    if (!nav) hits.push('no bottom bar');
    else if (covered(nav)) hits.push('bottom bar');
    for (const sheet of document.querySelectorAll('[data-slot="drawer-popup"]')) {
      if (covered(sheet)) hits.push(`sheet ${sheet.className}`);
    }
    return hits;
  });
}

const PHONE_LABELS = {
  en: {
    start: 'Start guide',
    ask: 'Ask AI',
    card: 'Card',
    target: /Write the summary/,
    send: 'Send request',
    next: 'Next',
    answer: 'Answer the question',
    guide: 'Guide',
  },
  ja: {
    start: 'ガイドを始める',
    ask: 'AI に依頼',
    card: 'カード',
    target: /要約を書く/,
    send: '依頼する',
    next: '次へ',
    answer: '質問に回答する',
    guide: '使い方ガイド',
  },
} as const;

for (const [locale, mode] of [
  ['en', 'light'],
  ['en', 'dark'],
  ['ja', 'light'],
  ['ja', 'dark'],
] as const) {
  test(`OB-08: at phone width the explanation stays clear of the bottom bar and the sheets (${locale}, ${mode})`, async ({ page, ownServe }, testInfo) => {
    const labels = PHONE_LABELS[locale];
    await setPreferences({ locale, theme: { mode, accent: 'blue' } }, ownServe.url.replace(/\/$/, ''));
    await page.setViewportSize(PHONE);
    await page.goto(boardPath(ownServe));
    const snap = async (name: string) =>
      testInfo.attach(`${locale}-${mode}-${name}`, { body: await page.screenshot(), contentType: 'image/png' });

    // Step 1: the request sheet is open and the explanation is the strip above it.
    await page.getByRole('button', { name: labels.start }).click();
    const ask = page.getByRole('dialog', { name: labels.ask });
    await expect(ask.getByRole('textbox')).not.toHaveValue('');
    await expect(page.locator('.onboarding-panel--compact')).toBeVisible();
    // The strip offers no action of its own: the open sheet is the step's action.
    await expect(page.locator('.onboarding-panel button')).toHaveCount(1);
    expect(await panelOverlaps(page)).toEqual([]);
    await snap('request');

    await ask.getByRole('button', { name: labels.card }).click();
    await page.getByRole('button', { name: labels.target }).click();
    await ask.getByRole('button', { name: labels.send }).click();

    // Step 2: the full explanation stands above the bottom bar.
    await expect(page.getByRole('button', { name: labels.next })).toBeVisible();
    expect(await panelOverlaps(page)).toEqual([]);
    await snap('planned');
    await page.getByRole('button', { name: labels.next }).click();

    // Step 3: the answer sheet is open under the strip.
    await page.getByRole('dialog', { name: labels.guide }).getByRole('button', { name: labels.answer }).click();
    await expect(page.locator('.onboarding-panel--compact')).toBeVisible();
    expect(await panelOverlaps(page)).toEqual([]);
    await snap('answer');

    // The bottom bar stays tappable over a sheet; a sheet it opens stops under the strip too.
    await page.locator('.phone-nav__item').last().click();
    await expect(page.locator('[data-slot="drawer-popup"]').last()).toBeVisible();
    expect(await panelOverlaps(page)).toEqual([]);
    await snap('settings');
  });
}

test('OB-07: a change of width in the middle of the guide keeps the screen it is on', async ({ page, ownServe }) => {
  await page.goto(boardPath(ownServe));
  await page.getByRole('button', { name: 'Start guide' }).click();
  await sendRequest(page);
  await page.getByRole('button', { name: 'Next' }).click();
  await expect(page.getByText('Guide 3 / 5')).toBeVisible();

  // To the phone: the same step, now over the phone screen.
  await page.setViewportSize(PHONE);
  await expect(page.getByText('Guide 3 / 5')).toBeVisible();
  // The phone screen is a shell without a name; the open guide dialog keeps the rest out of the accessibility tree.
  await expect(page.locator('.monitor-shell')).toBeVisible();

  // Back to the PC board: still step 3, the question still waits on its card.
  await page.setViewportSize({ width: 1280, height: 900 });
  await expect(page.getByText('Guide 3 / 5')).toBeVisible();
  await expect(page.locator('.monitor-shell')).toHaveCount(0);
  await expect(page.getByRole('dialog', { name: 'Guide' }).getByRole('button', { name: 'Answer the question' })).toBeVisible();
});
