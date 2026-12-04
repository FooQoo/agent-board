import { openAskAi } from '../../helpers/ask-ai';
import { expect, test } from '../../helpers/phone';

// An iPad held upright: the PC layout with a finger as the pointer. Each test has a data area and a serve of its own.
test.use({ viewport: { width: 834, height: 1194 }, hasTouch: true, isMobile: true });

test('opening Ask AI on a touch screen keeps the focus in the dialog but off the text field, so the keyboard stays down', async ({
  page,
  phone,
}) => {
  await phone.seed([{ title: 'Touch todo', lane: 'todo' }]);
  // The upright iPad shows the PC board, so the page is opened here rather than with the phone screen's `open`.
  await page.goto(`/?project=${phone.id}`);
  await expect(page.getByRole('region', { name: 'Todo' }).getByRole('button', { name: /Touch todo/ })).toBeVisible();
  const dialog = await openAskAi(page);
  await expect.poll(() => dialog.evaluate((element) => element.contains(document.activeElement))).toBe(true);
  const focused = await page.evaluate(() => {
    const active = document.activeElement as HTMLElement | null;
    return { tag: active?.tagName, editable: active?.isContentEditable === true };
  });
  expect(['INPUT', 'TEXTAREA']).not.toContain(focused.tag);
  expect(focused.editable).toBe(false);
});
