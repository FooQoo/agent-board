import { answerNote, askItem, listRow, messagesItem, openMessageList } from '../../helpers/answer';
import { askArgs, cliOk, mainProject, questionJson } from '../../helpers/cli';
import { requestField } from '../../helpers/ask-ai';
import { expect, test, type Page } from '../../helpers/fixtures';
import { installKeyboardStandIn, setKeyboard } from '../../helpers/keyboard';
import { openFreshBoard } from '../../helpers/questions';
import { settledBox, waitUntilStable } from '../../helpers/ui';

// The software keyboard on an iPhone-sized touch screen: the Ask AI sheet and the answer sheet shrink to the visible
// area above it, keep their buttons in view, and the memo being typed in stays in sight. Chromium stands in for Safari
// here: it shows no keyboard, so the visual viewport is shrunk by hand (helpers/keyboard.ts). The real Safari check is
// the phone entrance smoke on WebKit (smoke/phone-entrance.spec.ts).
test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

// Positions are compared with 2px of room for subpixel rounding.
const tolerance = 2;
const keyboard = 336;
const visibleBottom = 844 - keyboard;

test.beforeEach(async ({ page }) => {
  await installKeyboardStandIn(page);
});

test('the Ask AI sheet keeps its toolbar above the keyboard and its field at 16px, and returns when the keyboard goes', async ({ page }) => {
  await openFreshBoard(page);
  await askItem(page).tap();
  const sheet = page.getByRole('dialog', { name: 'Ask AI' });
  await expect(sheet).toBeVisible();
  const field = requestField(sheet);
  expect(await field.evaluate((element) => parseFloat(getComputedStyle(element).fontSize))).toBeGreaterThanOrEqual(16);
  const send = sheet.getByRole('button', { name: 'Send request' });
  await expect(send).toBeInViewport({ ratio: 1 });
  const closed = await settledBox(sheet);

  // The keyboard opens for the focused field; a smaller visual viewport alone is no keyboard.
  await field.focus();
  await setKeyboard(page, keyboard);
  await expect.poll(async () => (await send.boundingBox())?.y ?? 0).toBeLessThan(visibleBottom);
  const opened = await settledBox(sheet);
  const toolbar = await settledBox(send);
  // The toolbar ends above the keyboard, the sheet runs down to the keyboard and no further, and it keeps its chrome
  // (the close button) in view while only the field shrinks.
  expect(toolbar.y + toolbar.height).toBeLessThanOrEqual(visibleBottom + tolerance);
  expect(opened.y).toBeGreaterThanOrEqual(-tolerance);
  expect(opened.y + opened.height).toBeLessThanOrEqual(visibleBottom + tolerance);
  expect(opened.height).toBeLessThan(closed.height - tolerance);
  await expect(sheet.getByRole('button', { name: 'Close', exact: true })).toBeInViewport({ ratio: 1 });

  // Dismissing the keyboard blurs the field, which gives the phone bar and its strip back.
  await field.blur();
  await setKeyboard(page, 0);
  await expect.poll(async () => Math.abs(((await sheet.boundingBox())?.y ?? 0) - closed.y)).toBeLessThanOrEqual(tolerance);
});

// A question long enough that the memo field starts far below the first screen of the sheet.
const section = (n: number) =>
  `## Point ${n}\n\nDecide how existing users are handled, in what order they move, and how many questions to expect. See [design note ${n}](https://example.com/${n}).\n\n- Convert at the first sign-in\n- Ask for a new password\n`;
const longQuestion = `# Choosing a sign-in method\n\n${Array.from({ length: 10 }, (_, i) => section(i + 1)).join('\n')}`;

/** Ask the long question on card #13 (idle in Doing in the reset seed), and open it in the answer sheet from the list. */
async function openLongQuestion(page: Page) {
  await openFreshBoard(page);
  cliOk(mainProject, [
    ...askArgs(13, questionJson(longQuestion, [{ id: 'a', label: 'Email and password only' }, { id: 'b', label: 'Add external accounts' }])),
  ]);
  await expect(messagesItem(page)).toBeVisible();
  await openMessageList(page);
  await listRow(page, /Choosing a sign-in method/).click();
  const sheet = page.getByRole('dialog', { name: 'Messages' });
  await expect(sheet.getByRole('button', { name: 'Send answer' })).toBeVisible();
  return sheet;
}

test('a question opened from the list returns to it from the footer', async ({ page }) => {
  const sheet = await openLongQuestion(page);
  await expect(sheet.getByRole('heading', { name: 'Choosing a sign-in method' })).toBeVisible();
  await sheet.getByRole('button', { name: 'Back to list' }).click();
  await expect(sheet.getByRole('tab').first()).toBeVisible();
  await expect(sheet.getByRole('button', { name: 'Send answer' })).toHaveCount(0);
});

test('the answer sheet fills the visible area above the keyboard with its send button in view, and returns when it goes', async ({ page }) => {
  const sheet = await openLongQuestion(page);
  const send = sheet.getByRole('button', { name: 'Send answer' });
  await expect(send).toBeInViewport({ ratio: 1 });
  const closed = await settledBox(sheet);
  await answerNote(page).focus();

  await setKeyboard(page, keyboard);
  await expect.poll(async () => (await send.boundingBox())?.y ?? 0).toBeLessThan(visibleBottom);
  const opened = await settledBox(sheet);
  const sendBox = await settledBox(send);
  // The buttons end above the keyboard; the sheet runs from just under the status bar down to the keyboard.
  expect(sendBox.y + sendBox.height).toBeLessThanOrEqual(visibleBottom + tolerance);
  expect(opened.y + opened.height).toBeGreaterThanOrEqual(visibleBottom - tolerance);
  expect(opened.height).toBeLessThan(closed.height - tolerance);
  await expect(sheet.getByRole('button', { name: 'Close', exact: true })).toBeInViewport({ ratio: 1 });

  // Dismissing the keyboard blurs the field and puts the sheet back where it was.
  await answerNote(page).blur();
  await setKeyboard(page, 0);
  await expect.poll(async () => Math.abs(((await sheet.boundingBox())?.y ?? 0) - closed.y)).toBeLessThanOrEqual(tolerance);
});

for (const where of ['top', 'middle', 'bottom'] as const) {
  test(`the memo field stays fully visible when focused with the sheet scrolled to the ${where}`, async ({ page }) => {
    const sheet = await openLongQuestion(page);
    const memo = answerNote(page);
    const send = sheet.getByRole('button', { name: 'Send answer' });
    // The sheet's body is the scroller; it has no role or name.
    const body = sheet.locator('.surface__body');
    await settledBox(sheet);
    // The question is drawn after the sheet opens, so the scrollable height is waited for, not read once.
    await expect.poll(() => body.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeGreaterThan(844);

    await body.evaluate((el, at) => {
      el.scrollTop = at === 'top' ? 0 : at === 'middle' ? (el.scrollHeight - el.clientHeight) / 2 : el.scrollHeight;
    }, where);
    // The field takes the focus without the browser's own scroll, then the keyboard comes up.
    await memo.evaluate((el) => (el as HTMLTextAreaElement).focus({ preventScroll: true }));
    await setKeyboard(page, keyboard);
    await settledBox(sheet);
    await waitUntilStable(async () => [await memo.boundingBox(), await body.evaluate((el) => el.scrollTop)]);

    const visible = async () => {
      const field = await memo.boundingBox();
      const area = await body.boundingBox();
      const bar = await send.boundingBox();
      if (!field || !area || !bar) throw new Error('The sheet did not render.');
      return { field, area, bar };
    };
    const { field, area, bar } = await visible();
    expect(field.y).toBeGreaterThanOrEqual(area.y - tolerance);
    expect(field.y + field.height).toBeLessThanOrEqual(area.y + area.height + tolerance);
    expect(field.y + field.height).toBeLessThanOrEqual(bar.y + tolerance);
    expect(bar.y + bar.height).toBeLessThanOrEqual(visibleBottom + tolerance);

    // Typing more lines keeps the line being typed in sight.
    for (let i = 0; i < 12; i++) await page.keyboard.type(`line ${i}\n`);
    await waitUntilStable(async () => [await memo.boundingBox(), await body.evaluate((el) => el.scrollTop)]);
    const typed = await visible();
    expect(typed.field.y + typed.field.height).toBeLessThanOrEqual(typed.bar.y + tolerance);
    expect(typed.field.y + typed.field.height).toBeGreaterThan(typed.area.y);
    expect(typed.field.y).toBeLessThanOrEqual(typed.area.y + typed.area.height);
  });
}
