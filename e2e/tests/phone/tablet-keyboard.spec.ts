import { answerNote, openAnswer } from '../../helpers/answer';
import { openAskAi } from '../../helpers/ask-ai';
import { expect, test, type Locator, type Page } from '../../helpers/fixtures';
import { installKeyboardStandIn, setKeyboard } from '../../helpers/keyboard';
import { openFreshBoard } from '../../helpers/questions';

// The soft keyboard on iPad-sized touch screens, wide enough for the PC layout, so dialogs are centered, not sheets.
// With the keyboard up, the header and the submit button of every dialog a person types into stay in the visible area.
// The landscape screen is how a tablet is mostly held and leaves the least height above the keyboard. Chromium shows
// no keyboard, so the visual viewport is shrunk by hand (helpers/keyboard.ts).
const screens = [
  { name: 'landscape', width: 1180, height: 820, keyboard: 420 },
  { name: 'portrait', width: 820, height: 1180, keyboard: 340 },
  // A smaller iPad in landscape with the keyboard's shortcut bar: about 170px stay above it.
  { name: 'small landscape', width: 1000, height: 700, keyboard: 530 },
] as const;

// Two lines of the 16px text, which the field keeps even in the smallest strip above the keyboard.
const minFieldHeight = 48;

// Positions are compared with 2px of room for subpixel rounding.
const tolerance = 2;

async function openTaskEditor(page: Page): Promise<Locator> {
  await page.getByRole('button', { name: /^#14(?!\d)/ }).click();
  await page.getByRole('complementary', { name: 'Task details' }).getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: /^#14 / });
  await expect(dialog).toBeVisible();
  return dialog;
}

// Every dialog a person types into on the board.
const dialogs: {
  name: string;
  open: (page: Page) => Promise<Locator>;
  submit: string;
  field: (dialog: Locator, page: Page) => Locator;
  /** The box the field scrolls in, when it is not the field itself. */
  area?: (dialog: Locator) => Locator;
}[] = [
  { name: 'Ask AI', open: openAskAi, submit: 'Send request', field: (d) => d.getByRole('textbox').first() },
  { name: 'answer', open: (page) => openAnswer(page), submit: 'Send answer', field: (_d, page) => answerNote(page) },
  {
    name: 'task editor',
    open: openTaskEditor,
    submit: 'Save',
    field: (d) => d.getByRole('textbox', { name: 'Description (Markdown)' }),
    // The editor's scrolling box has no role or name.
    area: (d) => d.locator('.editor__box'),
  },
];

for (const screen of screens) {
  test.describe(screen.name, () => {
    test.use({ viewport: { width: screen.width, height: screen.height }, hasTouch: true });

    test.beforeEach(async ({ page }) => {
      await installKeyboardStandIn(page);
      await openFreshBoard(page);
    });

    for (const { name, open, submit, field: fieldOf, area } of dialogs) {
      test(`the ${name} dialog keeps its header and submit button above the keyboard`, async ({ page }) => {
        const dialog = await open(page);
        const button = dialog.getByRole('button', { name: submit, exact: true });
        await expect(button).toBeVisible();
        const limit = screen.height - screen.keyboard;
        // A smaller visual viewport with no text field focused (a pinch zoom, a toolbar) is no keyboard: the dialog
        // stays centered.
        await setKeyboard(page, screen.keyboard);
        await expect(page.locator('html')).not.toHaveAttribute('data-visual-keyboard', '');
        // The keyboard opens for a focused text field.
        const typed = fieldOf(dialog, page);
        await typed.focus();
        await expect(page.locator('html')).toHaveAttribute('data-visual-keyboard', '');
        await expect
          .poll(async () => {
            const box = await button.boundingBox();
            return box ? box.y + box.height : Infinity;
          })
          .toBeLessThanOrEqual(limit + tolerance);
        // The dialog's opening zoom (200ms) can still be running when the keyboard opens, and a box measured inside it
        // is a few pixels off; wait for the settled frame, which is what a person sees.
        await expect
          .poll(async () => {
            const box = await dialog.boundingBox();
            return box ? { top: box.y >= -tolerance, bottom: box.y + box.height <= limit + tolerance } : null;
          })
          .toEqual({ top: true, bottom: true });
        await expect(dialog.getByRole('button', { name: 'Close', exact: true }).first()).toBeInViewport({ ratio: 1 });
        // The field being typed in keeps a few lines in sight between the header and the footer.
        await expect
          .poll(async () => {
            const [field, footer, frame] = await Promise.all([(area ? area(dialog) : typed).boundingBox(), button.boundingBox(), dialog.boundingBox()]);
            if (!field || !footer || !frame) return 0;
            return Math.min(field.y + field.height, footer.y) - Math.max(field.y, frame.y);
          })
          .toBeGreaterThanOrEqual(minFieldHeight);

        await setKeyboard(page, 0);
        await expect(page.locator('html')).not.toHaveAttribute('data-visual-keyboard', '');
      });
    }
  });
}
