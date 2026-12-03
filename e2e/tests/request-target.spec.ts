import { expect, test } from '../helpers/fixtures';
import type { Locator, Page } from '@playwright/test';
import { mainProject, resetBoard } from '../helpers/cli';
import { resetPreferences } from '../helpers/preferences';
import { fillRequest, openAskAi, requestField } from '../helpers/ask-ai';
import { askItem } from '../helpers/answer';
import { waitForSync } from '../helpers/ui';

// The "Card" button of the Ask AI composer: a popover on the board, a second sheet on a phone. The
// request is for one card or none; one line says what a send will do.

const TEXT = 'Fix the sign-in message';

test.afterEach(() => resetPreferences());

test.beforeEach(async () => {
  resetBoard(mainProject);
  await resetPreferences();
});

const cardButton = (composer: Locator) => composer.getByRole('button', { name: 'Card', exact: true });
const picker = (page: Page) => page.getByRole('dialog', { name: 'Target card' });
const row = (page: Page, id: number) => picker(page).getByRole('button', { name: new RegExp(`#${id}(?!\\d)`) });

async function checkFlow(page: Page, composer: Locator) {
  const field = requestField(composer);
  await fillRequest(composer, TEXT);
  // On a phone the preview folds into one line while the field has the focus; leaving the field
  // brings the full line back.
  await field.blur();
  await expect(cardButton(composer)).toHaveText('Card');
  await expect(composer.getByText('Starts a planning session')).toBeVisible();

  // A Doing card shows only its agent status, the others only their lane; a Done card is disabled.
  await cardButton(composer).click();
  await expect(picker(page)).toBeVisible();
  await expect(row(page, 11)).toContainText('Running');
  await expect(row(page, 11)).not.toContainText('Doing');
  await expect(row(page, 13)).toContainText('Idle');
  await expect(row(page, 15)).toContainText('Todo');
  await expect(row(page, 8)).toBeDisabled();

  // Search by number, then pick: the picker closes, the button keeps its label, one line explains.
  const search = picker(page).getByRole('searchbox', { name: /Search cards/ });
  await search.fill('15');
  await expect(picker(page).getByRole('listitem')).toHaveCount(1);
  await row(page, 15).click();
  await expect(picker(page)).toBeHidden();
  await expect(cardButton(composer)).toHaveText('Card');
  await expect(composer.getByText(/Saved on the card/)).toBeVisible();
  await expect(field).toHaveValue(TEXT);

  // Another card, another line; the cross removes the card.
  await cardButton(composer).click();
  await row(page, 11).click();
  await expect(composer.getByText(/Delivered to the running session/)).toBeVisible();
  await cardButton(composer).click();
  await row(page, 13).click();
  await expect(composer.getByText('Resumes the saved session with this note')).toBeVisible();
  await composer.getByRole('button', { name: 'Remove the target' }).click();
  await expect(composer.getByText('Starts a planning session')).toBeVisible();
  await expect(cardButton(composer)).toHaveText('Card');
}

async function checkSend(page: Page, composer: Locator) {
  await fillRequest(composer, TEXT);
  await cardButton(composer).click();
  await row(page, 15).click();
  const sent = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith('/messages/requests'));
  await composer.getByRole('button', { name: 'Send request' }).click();
  const body = (await sent).postData() ?? '';
  expect(body).toMatch(/name="targetTaskId"\r\n\r\n15\r\n/);
  await expect(composer).toBeHidden();
}

async function checkKeyboard(page: Page, composer: Locator) {
  await fillRequest(composer, TEXT);
  await cardButton(composer).focus();
  await page.keyboard.press('Enter');
  await expect(picker(page)).toBeVisible();
  const search = picker(page).getByRole('searchbox', { name: /Search cards/ });
  // A sheet keeps its own body focused when it opens; the popover goes straight to the search field.
  if (!(await search.evaluate((element) => element === document.activeElement))) await page.keyboard.press('Tab');
  await expect(search).toBeFocused();
  await page.keyboard.type('15');
  await page.keyboard.press('Tab');
  await expect(row(page, 15)).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(picker(page)).toBeHidden();
  await expect(cardButton(composer)).toHaveText('Card');
  await expect(cardButton(composer)).toBeFocused();

  // Escape closes the picker only; the composer stays and the button has the focus again.
  await page.keyboard.press('Enter');
  await expect(picker(page)).toBeVisible();
  // Escape goes to the top layer only once the picker has taken the focus (a sheet slides in first).
  await expect.poll(() => picker(page).evaluate((element) => element.contains(document.activeElement))).toBe(true);
  await page.keyboard.press('Escape');
  await expect(picker(page)).toBeHidden();
  await expect(composer).toBeVisible();
  await expect(cardButton(composer)).toBeFocused();
  await expect(cardButton(composer)).toHaveText('Card');
}

test.describe('on the board', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/');
    await waitForSync(page);
  });

  test('the picker is a popover above the button and names one card', async ({ page }) => {
    const composer = await openAskAi(page);
    await checkFlow(page, composer);
    const button = await cardButton(composer).boundingBox();
    await cardButton(composer).click();
    const popover = await picker(page).boundingBox();
    if (!button || !popover) throw new Error('The picker did not render.');
    expect(popover.y + popover.height).toBeLessThanOrEqual(button.y + 1);
  });

  test('the card number goes to the server with the text', async ({ page }) => {
    await checkSend(page, await openAskAi(page));
  });

  test('the keyboard reaches the button, search and rows', async ({ page }) => {
    await checkKeyboard(page, await openAskAi(page));
  });
});

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  test.beforeEach(async ({ page }) => {
    await page.goto('/');
    await expect(askItem(page)).toBeVisible();
  });

  const open = async (page: Page) => {
    await askItem(page).click();
    const composer = page.getByRole('dialog', { name: 'Ask AI' });
    await expect(composer).toBeVisible();
    return composer;
  };

  test('the picker is a sheet over the composer and names one card', async ({ page }) => {
    const composer = await open(page);
    await checkFlow(page, composer);
    await cardButton(composer).tap();
    await expect(picker(page)).toBeVisible();
    // The sheet slides in; once it has settled it fits the screen.
    await expect
      .poll(async () => {
        const sheet = await picker(page).boundingBox();
        return sheet ? sheet.x + sheet.width <= 391 && sheet.y + sheet.height <= 845 : false;
      })
      .toBe(true);
  });

  test('the card number goes to the server with the text', async ({ page }) => {
    await checkSend(page, await open(page));
  });

  test('the keyboard reaches the button, search and rows', async ({ page }) => {
    await checkKeyboard(page, await open(page));
  });
});

test.describe('the stop choice and the planning start', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/');
    await waitForSync(page);
  });

  const fulfillRequest = async (page: Page, status: number, body: unknown) => {
    const seen: string[] = [];
    await page.route('**/api/projects/*/messages/requests', async (route) => {
      seen.push(route.request().postData() ?? '');
      await route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body) });
    });
    return seen;
  };

  test('a Running card offers a note or a stop, and the stop is sent with the request', async ({ page }) => {
    const seen = await fulfillRequest(page, 201, { request: { id: 'Q-1' } });
    const composer = await openAskAi(page);
    await fillRequest(composer, TEXT);
    await cardButton(composer).click();
    await row(page, 11).click();
    const note = composer.getByRole('radio', { name: 'Send note' });
    const stop = composer.getByRole('radio', { name: 'Stop the run' });
    await expect(note).toBeChecked();
    // The two choices are the same size.
    const [a, b] = [await note.locator('xpath=..').boundingBox(), await stop.locator('xpath=..').boundingBox()];
    expect(Math.round(a?.width ?? 0)).toBe(Math.round(b?.width ?? 1));
    expect(Math.round(a?.height ?? 0)).toBe(Math.round(b?.height ?? 1));
    expect(a?.height).toBeGreaterThanOrEqual(44);
    await stop.click();
    await expect(composer.getByText('Stops the run; the session is kept so you can resume it')).toBeVisible();
    await composer.getByRole('button', { name: 'Stop and send' }).click();
    await expect(composer).toBeHidden();
    expect(seen[0]).toMatch(/name="targetTaskId"\r\n\r\n11\r\n/);
    expect(seen[0]).toMatch(/name="stop"\r\n\r\ntrue\r\n/);
  });

  test('a card that waits on an answer shows its question and can withdraw it', async ({ page }) => {
    const seen = await fulfillRequest(page, 201, { request: { id: 'Q-1' } });
    const composer = await openAskAi(page);
    await fillRequest(composer, TEXT);
    await cardButton(composer).click();
    await expect(row(page, 12)).toContainText('Awaiting answer');
    await row(page, 12).click();
    await expect(composer.getByText("AI's question")).toBeVisible();
    await expect(composer.getByRole('button', { name: 'Send answer' })).toBeVisible();
    await composer.getByRole('radio', { name: 'Send a different request' }).click();
    await composer.getByRole('button', { name: 'Send request' }).click();
    await expect(composer).toBeHidden();
    expect(seen[0]).toMatch(/name="ifAwaiting"\r\n\r\nwithdraw\r\n/);
  });
});

test.describe('a request with no card', () => {
  test.use({ dropPlanPart: false });

  test('starts the planning session, and shows the reason when it cannot start', async ({ page }) => {
    await page.goto('/');
    await waitForSync(page);
    const composer = await openAskAi(page);
    await fillRequest(composer, TEXT);
    const sent = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith('/messages/requests'));
    await composer.getByRole('button', { name: 'Send request' }).click();
    expect((await sent).postData() ?? '').toMatch(/name="plan"\r\n\r\ntrue\r\n/);
    // The fixture's agent has no tool, so the server refuses and the form keeps the text.
    await expect(composer.getByRole('alert')).toContainText('no tool');
    await expect(requestField(composer)).toHaveValue(TEXT);
  });

  test('going on to implementation is off by default, the same size as its neighbour, and sent when chosen', async ({ page }) => {
    const seen: string[] = [];
    await page.route('**/api/projects/*/messages/requests', async (route) => {
      seen.push(route.request().postData() ?? '');
      await route.fulfill({ status: 201, contentType: 'application/json', body: JSON.stringify({ request: { id: 'Q-1' } }) });
    });
    for (const implement of [false, true]) {
      // A sent request opens the Messages panel, so each round starts from the board again.
      await page.goto('/');
      await waitForSync(page);
      const composer = await openAskAi(page);
      await fillRequest(composer, TEXT);
      const planOnly = composer.getByRole('radio', { name: 'Plan only' });
      const through = composer.getByRole('radio', { name: 'Go on to implementation' });
      await expect(planOnly).toBeChecked();
      // Equal up to the rounding of a half pixel. The composer may still be settling as it opens, so measure until the two agree.
      await expect
        .poll(async () => {
          const [a, b] = [await planOnly.locator('xpath=..').boundingBox(), await through.locator('xpath=..').boundingBox()];
          return Math.max(Math.abs((a?.width ?? 0) - (b?.width ?? 99)), Math.abs((a?.height ?? 0) - (b?.height ?? 99)));
        })
        .toBeLessThanOrEqual(1);
      if (implement) {
        await through.click();
        await expect(composer.getByText(/a small request goes on to implementation/)).toBeVisible();
      }
      // A card takes the place of the choice: a note is not planned.
      await cardButton(composer).click();
      await row(page, 15).click();
      await expect(composer.getByRole('radio', { name: 'Go on to implementation' })).toBeHidden();
      await composer.getByRole('button', { name: 'Remove the target' }).click();
      await expect(composer.getByRole('radio', { name: 'Plan only' })).toBeVisible();
      await composer.getByRole('button', { name: 'Send request' }).click();
      await expect(composer).toBeHidden();
    }
    expect(seen[0]).toMatch(/name="plan"\r\n\r\ntrue\r\n/);
    expect(seen[0]).not.toContain('name="implement"');
    expect(seen[1]).toMatch(/name="plan"\r\n\r\ntrue\r\n/);
    expect(seen[1]).toMatch(/name="implement"\r\n\r\ntrue\r\n/);
  });
});
