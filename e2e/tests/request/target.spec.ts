import type { Locator, Page } from '@playwright/test';
import { fillRequest, openComposer, requestField } from '../../helpers/ask-ai';
import { expect, test } from '../../helpers/fixtures';
import { openFreshBoard } from '../../helpers/questions';

// The "Card" button of the Ask AI composer: a popover on the board, a second sheet on a phone. The request is for
// one card or none, and one line says what a send will do. The cards the picker lists are the reset board's: #11 is
// running, #12 waits on an answer, #13 is idle, #15 is in Todo, and #8 is Done. Each test starts from the reset board.

const TEXT = 'Fix the sign-in message';

const cardButton = (composer: Locator) => composer.getByRole('button', { name: 'Card', exact: true });
const picker = (page: Page) => page.getByRole('dialog', { name: 'Target card' });
const row = (page: Page, id: number) => picker(page).getByRole('button', { name: new RegExp(`#${id}(?!\\d)`) });

/** Answers the next requests with `status` and `body` and collects what the page posts. */
async function fulfillRequests(page: Page, status: number, body: unknown): Promise<string[]> {
  const seen: string[] = [];
  await page.route('**/api/projects/*/messages/requests', async (route) => {
    seen.push(route.request().postData() ?? '');
    await route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body) });
  });
  return seen;
}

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

for (const [name, viewport] of [
  ['the board', { width: 1280, height: 900 }],
  ['a phone', { width: 390, height: 844 }],
] as const) {
  test.describe(`on ${name}`, () => {
    test.use({ viewport, hasTouch: name === 'a phone', isMobile: name === 'a phone' });

    test.beforeEach(async ({ page }) => {
      await openFreshBoard(page);
    });

    test('the picker names one card and says what a send will do', async ({ page }) => {
      await checkFlow(page, await openComposer(page));
    });

    test('the card number goes to the server with the text', async ({ page }) => {
      await checkSend(page, await openComposer(page));
    });

    test('the keyboard reaches the button, search, and rows', async ({ page }) => {
      await checkKeyboard(page, await openComposer(page));
    });
  });
}

test.describe('the stop choice and the withdraw choice', () => {
  test.beforeEach(async ({ page }) => {
    await openFreshBoard(page);
  });

  test('a Running card offers a note or a stop, and the stop is sent with the request', async ({ page }) => {
    const seen = await fulfillRequests(page, 201, { request: { id: 'Q-1' } });
    const composer = await openComposer(page);
    await fillRequest(composer, TEXT);
    await cardButton(composer).click();
    await row(page, 11).click();
    await expect(composer.getByRole('radio', { name: 'Send note' })).toBeChecked();
    await composer.getByRole('radio', { name: 'Stop the run' }).click();
    await expect(composer.getByText('Stops the run; the session is kept so you can resume it')).toBeVisible();
    await composer.getByRole('button', { name: 'Stop and send' }).click();
    await expect(composer).toBeHidden();
    expect(seen[0]).toMatch(/name="targetTaskId"\r\n\r\n11\r\n/);
    expect(seen[0]).toMatch(/name="stop"\r\n\r\ntrue\r\n/);
  });

  test('a card that waits on an answer shows its question and can withdraw it', async ({ page }) => {
    const seen = await fulfillRequests(page, 201, { request: { id: 'Q-1' } });
    const composer = await openComposer(page);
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

  test.beforeEach(async ({ page }) => {
    await openFreshBoard(page);
  });

  test('starts the planning session, and shows the reason when it cannot start', async ({ page }) => {
    const composer = await openComposer(page);
    await fillRequest(composer, TEXT);
    const sent = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith('/messages/requests'));
    await composer.getByRole('button', { name: 'Send request' }).click();
    expect((await sent).postData() ?? '').toMatch(/name="plan"\r\n\r\ntrue\r\n/);
    // The reset board's agent has no tool, so the server refuses and the form keeps the text.
    await expect(composer.getByRole('alert')).toContainText('no tool');
    await expect(requestField(composer)).toHaveValue(TEXT);
  });

  for (const implement of [false, true]) {
    test(`going on to implementation is ${implement ? 'sent when chosen' : 'off by default'}`, async ({ page }) => {
      const seen = await fulfillRequests(page, 201, { request: { id: 'Q-1' } });
      const composer = await openComposer(page);
      await fillRequest(composer, TEXT);
      await expect(composer.getByRole('radio', { name: 'Plan only' })).toBeChecked();
      if (implement) {
        await composer.getByRole('radio', { name: 'Go on to implementation' }).click();
        await expect(composer.getByText(/a small request goes on to implementation/)).toBeVisible();
      }
      await composer.getByRole('button', { name: 'Send request' }).click();
      await expect(composer).toBeHidden();
      expect(seen[0]).toMatch(/name="plan"\r\n\r\ntrue\r\n/);
      if (implement) expect(seen[0]).toMatch(/name="implement"\r\n\r\ntrue\r\n/);
      else expect(seen[0]).not.toContain('name="implement"');
    });
  }

  test('choosing a card takes the place of the choice, and removing the card brings it back', async ({ page }) => {
    const composer = await openComposer(page);
    await fillRequest(composer, TEXT);
    await composer.getByRole('radio', { name: 'Go on to implementation' }).click();
    // A card takes the place of the choice: a note is not planned.
    await cardButton(composer).click();
    await row(page, 15).click();
    await expect(composer.getByRole('radio', { name: 'Go on to implementation' })).toBeHidden();
    await composer.getByRole('button', { name: 'Remove the target' }).click();
    await expect(composer.getByRole('radio', { name: 'Plan only' })).toBeVisible();
  });
});
