import { phoneBar } from '../../helpers/board-ui';
import { expect, test } from '../../helpers/phone';

// The Home Screen app on an iPhone with a Dynamic Island. The browser reports no safe area, so the test sets the
// variables the page reads (`--safe-top` and `--safe-bottom` in app.css) to what the device would report, and checks
// that the header starts below the status bar and the bottom bar floats above the home indicator.
const phone = { width: 393, height: 852, top: 59, bottom: 34 };
test.use({ viewport: { width: phone.width, height: phone.height }, hasTouch: true, isMobile: true });

test.beforeEach(async ({ page, phone: board }) => {
  await board.seed([{ title: 'Safe card', lane: 'todo' }]);
  await board.open(page);
  await page.addStyleTag({ content: `:root { --safe-top: ${phone.top}px; --safe-bottom: ${phone.bottom}px; }` });
});

test('the header row stays below the status bar', async ({ page, phone: board }) => {
  // The project's name is the first control of the header row; it must not sit under the status bar.
  const projectButton = page.getByRole('button', { name: board.project });
  await expect.poll(async () => (await projectButton.boundingBox())?.y ?? 0).toBeGreaterThanOrEqual(phone.top);
});

test('the bottom bar floats above the home indicator', async ({ page }) => {
  const bar = phoneBar(page);
  await expect
    .poll(async () => {
      const box = await bar.boundingBox();
      return box ? box.y + box.height : Infinity;
    })
    .toBeLessThanOrEqual(phone.height - phone.bottom + 1);
});
