import { mainProject, projectId, resetBoard } from '../../helpers/cli';
import { expect, test, type Locator, type Page } from '../../helpers/fixtures';
import { waitForSync } from '../../helpers/ui';

// The width of the details panel: dragging the handle changes it, the width is kept in the browser and comes back
// after a reload, a stored value that is not a valid width is ignored, and a browser that cannot store it keeps the
// width for the page's life. The default is 360px and the limits are 280 and 560px.
const STORAGE_KEY = 'agboard.detailWidth';

test.use({ viewport: { width: 1280, height: 900 } });

test.beforeEach(() => {
  resetBoard(mainProject);
});

const panel = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const handle = (page: Page) => page.getByRole('separator', { name: 'Resize task details' });

async function open(page: Page): Promise<void> {
  await page.goto(`/?project=${projectId(mainProject)}`);
  await waitForSync(page);
  await expect(handle(page)).toBeVisible();
}

async function box(locator: Locator) {
  const found = await locator.boundingBox();
  if (!found) throw new Error('element has no box');
  return found;
}

const panelWidth = async (page: Page) => Math.round((await box(panel(page))).width);

/** Drag the handle by `dx` pixels (negative is left) with a real mouse. */
async function dragBy(page: Page, dx: number): Promise<void> {
  const h = await box(handle(page));
  const y = h.y + h.height / 2;
  const x = h.x + h.width / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx, y, { steps: 8 });
  await page.mouse.up();
}

test('the handle is a vertical separator, and the drag stops at the limits', async ({ page }) => {
  await open(page);
  await expect(handle(page)).toHaveAttribute('aria-orientation', 'vertical');
  expect(await panelWidth(page)).toBe(360);

  await dragBy(page, -2000);
  await expect.poll(() => panelWidth(page)).toBe(560);
  await dragBy(page, 2000);
  await expect.poll(() => panelWidth(page)).toBe(280);
  await dragBy(page, -200);
  await expect.poll(() => panelWidth(page)).toBe(480);
});

test('the dragged width is stored and survives a reload', async ({ page }) => {
  await open(page);
  await dragBy(page, -120);
  await expect.poll(() => panelWidth(page)).toBe(480);
  expect(await page.evaluate((key) => localStorage.getItem(key), STORAGE_KEY)).toBe('480');
  await page.reload();
  await waitForSync(page);
  await expect.poll(() => panelWidth(page)).toBe(480);
});

for (const stored of ['abc', '600', '279']) {
  test(`a stored width of ${stored} falls back to 360px`, async ({ page }) => {
    await page.addInitScript(([key, value]) => localStorage.setItem(key, value), [STORAGE_KEY, stored] as const);
    await open(page);
    expect(await panelWidth(page)).toBe(360);
  });
}

test('a browser that cannot store the width still keeps it while the page is open', async ({ page }) => {
  await page.addInitScript(() => {
    Storage.prototype.setItem = () => {
      throw new DOMException('The storage is full.', 'QuotaExceededError');
    };
  });
  await open(page);
  await dragBy(page, -120);
  await expect.poll(() => panelWidth(page)).toBe(480);
  // Opening and closing a card does not give the width back.
  await page.getByRole('button', { name: /^#8(?!\d)/ }).click();
  await expect(panel(page).getByRole('heading', { level: 2 })).toHaveText('Initialize the board');
  expect(await panelWidth(page)).toBe(480);
});
