import { expect, test, type Page } from '../helpers/fixtures';
import { askArgs, cliOk, decisionJson, mainProject, projectId, resetBoard } from '../helpers/cli';
import { answerButton } from '../helpers/answer';
import { resetPreferences, setPreferences, type Locale, type Mode } from '../helpers/preferences';
import { waitForSync } from '../helpers/ui';

// A portrait tablet (768px) shows the PC board. Nothing in a lane may be cut at its edge: the four
// lanes share the width, the answer button wraps its label rather than cutting it, and with a card
// open the lanes scroll one at a time, stop at a lane's edge, and show which side has more.

const TABLET = { width: 768, height: 1024 };

test.beforeEach(async () => {
  resetBoard(mainProject);
  await resetPreferences();
});

test.afterEach(() => resetPreferences());

async function open(page: Page, locale: Locale, mode: Mode): Promise<void> {
  await setPreferences({ locale, theme: { mode, accent: 'blue' } });
  await page.setViewportSize(TABLET);
  await page.goto(`/?project=${projectId(mainProject)}`);
  await waitForSync(page);
}

const lanes = (page: Page) => page.locator('.board__lanes');

/** The lanes' boxes, left to right, and the edges of the area that shows them. */
async function laneBoxes(page: Page) {
  return lanes(page).evaluate((area) => {
    const frame = area.getBoundingClientRect();
    return {
      left: frame.left,
      right: frame.right,
      scrolls: area.scrollWidth - area.clientWidth > 1,
      lanes: [...area.querySelectorAll('.lane')].map((lane) => {
        const box = lane.getBoundingClientRect();
        return { left: box.left, right: box.right, width: box.width };
      }),
    };
  });
}

/** Every lane is either wholly inside the area or wholly outside it: none rests cut at an edge. */
function noLaneCut(view: Awaited<ReturnType<typeof laneBoxes>>): void {
  for (const lane of view.lanes) {
    const inside = lane.left >= view.left - 1 && lane.right <= view.right + 1;
    const outside = lane.right <= view.left + 1 || lane.left >= view.right - 1;
    expect(inside || outside, `lane at ${lane.left}..${lane.right} in ${view.left}..${view.right}`).toBe(true);
  }
}

/** The scroll position stops changing (a smooth scroll or a snap has settled). */
async function settled(page: Page): Promise<void> {
  let last = -1;
  await expect
    .poll(async () => {
      const now = await lanes(page).evaluate((area) => area.scrollLeft);
      const same = now === last;
      last = now;
      return same;
    })
    .toBe(true);
}

for (const locale of ['en', 'ja'] as const) {
  for (const mode of ['light', 'dark'] as const) {
    test(`${locale}, ${mode}: at 768px the four lanes, the answer button and the Done lane's bar are whole`, async ({ page }, testInfo) => {
      cliOk(mainProject, ['--json', ...askArgs('13', decisionJson('Which way?'))]);
      await open(page, locale, mode);

      // The four lanes share the width: none scrolls out at the right.
      const board = await laneBoxes(page);
      expect(board.lanes).toHaveLength(4);
      expect(board.scrolls).toBe(false);
      for (const lane of board.lanes) expect(lane.right).toBeLessThanOrEqual(TABLET.width);

      // The answer button shows its whole label, wrapping onto a second line when the lane is narrow.
      const button = answerButton(page, 13);
      await expect(button).toHaveText(locale === 'ja' ? '質問に回答する' : 'Answer the question');
      const label = await button.locator('.decision-answer-button__label').evaluate((el) => ({
        cut: el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1,
        ellipsis: getComputedStyle(el).textOverflow === 'ellipsis',
      }));
      expect(label).toEqual({ cut: false, ellipsis: false });
      const buttonBox = await button.boundingBox();
      const doing = await page.locator('.lane[data-column="doing"]').boundingBox();
      expect(buttonBox && doing && buttonBox.x + buttonBox.width <= doing.x + doing.width).toBe(true);
      await page.screenshot({ path: testInfo.outputPath('board.png') });

      // The Done lane's selection: the bar and its two buttons stay inside the lane and the window.
      await page.locator('.lane-header__archive').click();
      const bar = page.locator('.lane[data-column="done"] .backlog-bar');
      await expect(bar).toBeVisible();
      const done = await page.locator('.lane[data-column="done"]').boundingBox();
      for (const control of await bar.getByRole('button').all()) {
        const box = await control.boundingBox();
        expect(box && done && box.x >= done.x && box.x + box.width <= done.x + done.width).toBe(true);
        expect(box && box.x + box.width <= TABLET.width).toBe(true);
        const whole = await control.evaluate((el) => el.scrollWidth <= el.clientWidth + 1);
        expect(whole).toBe(true);
      }
      await page.screenshot({ path: testInfo.outputPath('done-selection.png') });
    });
  }
}

for (const locale of ['en', 'ja'] as const) {
  test(`${locale}: at 768px an open card leaves no lane cut in half, shows the cue, and keeps its lane in view`, async ({ page }, testInfo) => {
    await open(page, locale, 'light');
    const doneCard = page.locator('.lane[data-column="done"] .card').first();
    await doneCard.click();
    await expect(page.locator('.app__body[data-detail="shown"]')).toBeVisible();
    await expect(lanes(page)).toHaveAttribute('data-fit', 'pair');
    await settled(page);

    // The lanes scroll sideways, two at a time, and the open card's lane (Done) is in view.
    let view = await laneBoxes(page);
    expect(view.scrolls).toBe(true);
    noLaneCut(view);
    const doneLane = view.lanes[3];
    expect(doneLane.left).toBeGreaterThanOrEqual(view.left);
    expect(doneLane.right).toBeLessThanOrEqual(view.right);

    // The lanes on the left are out of view: a cue says so, and only on that side.
    const before = page.locator('.board__lanes-cue[data-side="before"]');
    const after = page.locator('.board__lanes-cue[data-side="after"]');
    await expect(before).toBeVisible();
    await expect(after).toHaveCount(0);
    await page.screenshot({ path: testInfo.outputPath('detail-open.png') });

    // The cue's button brings the lanes on the left in, one at a time, each stop at a lane's edge.
    const back = before.getByRole('button', { name: locale === 'ja' ? '左のレーンを表示' : 'Show the lanes on the left' });
    await back.click();
    await settled(page);
    noLaneCut(await laneBoxes(page));
    await back.click();
    await settled(page);
    view = await laneBoxes(page);
    noLaneCut(view);
    expect(view.lanes[0].left).toBeGreaterThanOrEqual(view.left);
    await expect(before).toHaveCount(0);
    await expect(after).toBeVisible();
    // The pressed cue went away at the start: its focus moved to the cue on the other side.
    await expect(after.getByRole('button')).toBeFocused();
    await page.screenshot({ path: testInfo.outputPath('detail-open-start.png') });
  });
}
