import { answerDialog, listRow, messageBand, messageList, openMessageList } from '../../helpers/answer';
import { fillRequest, openComposer, requestField, sendRequest } from '../../helpers/ask-ai';
import { cliOk, listTasks, mainProject } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { messagesOf, openFreshBoard } from '../../helpers/questions';
import { readBoardAfterReset, waitForSync } from '../../helpers/ui';

// The request you type into Ask AI: where it goes when it is sent, what a refused send keeps, and what closing the
// form asks. A request with no card is a message, not a task, so it waits in the Messages list until an agent picks
// it up or you withdraw it. The composer is a dialog on the board and a sheet on a phone. Each test starts from the
// reset board.

const sentRequest = /^Request You → AI/;

test.describe('on the board', () => {
  test.beforeEach(async ({ page }) => {
    await openFreshBoard(page);
  });

  test('a sent request is a message that waits in the Messages list, not a task', async ({ page }) => {
    const mine = messageBand(page).getByRole('listitem').filter({ hasText: /^Your requests/ });
    await expect(mine).toContainText('0');

    const composer = await openComposer(page);
    await fillRequest(composer, 'Add a reset link to the login page.');
    await sendRequest(composer);

    const [request] = messagesOf('request');
    expect(request).toMatchObject({ body: expect.stringContaining('Add a reset link to the login page.'), status: 'open' });
    expect(listTasks(mainProject).some((task) => task.title.includes('reset link'))).toBe(false);

    // Sending opens the Messages list on "Your requests", where the sent request waits for an AI.
    const list = messageList(page);
    await expect(list.getByRole('tab', { name: /^Your requests/ })).toHaveAttribute('aria-selected', 'true');
    await expect(listRow(page, sentRequest)).toContainText('Waiting to be picked up');
  });

  test('a withdrawn request stays in the list as a closed one, and removing it from the list keeps its record', async ({ page }) => {
    cliOk(mainProject, ['message', 'send', '--actor', 'human', '--text=Add a reset link to the login page.']);
    await openSentRequests(page);
    await listRow(page, sentRequest).click();
    await expect(answerDialog(page)).toContainText('Add a reset link to the login page.');
    await answerDialog(page).getByRole('button', { name: 'Withdraw' }).click();

    await expect(answerDialog(page).getByRole('tab', { name: /^Your requests/ })).toBeVisible();
    const closed = listRow(page, sentRequest);
    await expect(closed).toContainText('Closed');
    await expect(closed).not.toContainText('Waiting to be picked up');
    expect(messagesOf('request')[0].status).toBe('withdrawn');

    // The trash button asks first, then removes the request from the list; the record stays.
    await answerDialog(page).getByRole('button', { name: /^Remove Q-\d+ from the list$/ }).click();
    await expect(answerDialog(page)).toContainText('The request is removed from the list.');
    await answerDialog(page).getByRole('button', { name: 'Remove', exact: true }).click();
    await expect(listRow(page, sentRequest)).toHaveCount(0);
    expect(messagesOf('request')[0].status).toBe('withdrawn');

    // It stays out of the list after the page is read again.
    await page.reload();
    await waitForSync(page);
    await openMessageList(page);
    await messageList(page).getByRole('tab', { name: /^Your requests/ }).click();
    await expect(listRow(page, sentRequest)).toHaveCount(0);
  });

  test('a request that fails keeps what was typed, shows the reason, and can be sent again', async ({ page }) => {
    let mode: 'reject' | 'abort' | 'pass' = 'reject';
    await page.route('**/api/projects/*/messages/requests', async (route) => {
      if (route.request().method() !== 'POST') return route.fallback();
      if (mode === 'abort') return route.abort('failed');
      if (mode === 'reject') {
        return route.fulfill({
          status: 500,
          contentType: 'application/json',
          body: JSON.stringify({ error: { reason: 'The storage is busy.' } }),
        });
      }
      return route.fallback();
    });

    const ask = await openComposer(page);
    await fillRequest(ask, 'Typed request');
    const sendButton = ask.getByRole('button', { name: 'Send request' });
    await sendButton.click();
    await expect(ask.getByRole('alert')).toBeVisible();
    const keepsInput = async () => {
      await expect(ask).toBeVisible();
      await expect(requestField(ask)).toHaveValue('Typed request');
      await expect(sendButton).toBeEnabled();
    };
    await keepsInput();
    expect(messagesOf('request')).toHaveLength(0);

    mode = 'abort';
    await sendButton.click();
    // A request that never reached the server shows an error, and what was typed stays.
    await expect(ask.getByRole('alert')).not.toBeEmpty();
    await keepsInput();

    mode = 'pass';
    await sendRequest(ask);
    expect(messagesOf('request').map((request) => request.body).join('\n')).toContain('Typed request');
    await expect(messageList(page).getByRole('tab', { name: /^Your requests/ })).toHaveAttribute('aria-selected', 'true');
  });

  test('closing with text asks first, and an empty form closes at once', async ({ page }) => {
    let dialog = await openComposer(page);
    await dialog.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(dialog).toHaveCount(0);

    dialog = await openComposer(page);
    await fillRequest(dialog, 'Do not lose this');
    const question = page.getByRole('dialog', { name: 'Discard changes?' });
    for (const close of [
      () => dialog.getByRole('button', { name: 'Close', exact: true }).click(),
      () => page.keyboard.press('Escape'),
    ]) {
      await close();
      await expect(question).toBeVisible();
      await question.getByRole('button', { name: 'Keep editing' }).click();
      await expect(question).toHaveCount(0);
      await expect(requestField(dialog)).toHaveValue('Do not lose this');
    }
    await page.keyboard.press('Escape');
    await question.getByRole('button', { name: 'Discard and close' }).click();
    await expect(dialog).toHaveCount(0);
  });

  test('a successful send closes without asking', async ({ page }) => {
    const dialog = await openComposer(page);
    await fillRequest(dialog, 'Send it');
    await sendRequest(dialog);
    await expect(page.getByRole('dialog', { name: 'Discard changes?' })).toHaveCount(0);
  });
});

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  test.beforeEach(async ({ page }) => {
    await openFreshBoard(page);
  });

  test('closing the sheet with text asks first, and an empty sheet closes at once', async ({ page }) => {
    let sheet = await openComposer(page);
    await sheet.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(sheet).toHaveCount(0);

    sheet = await openComposer(page);
    await requestField(sheet).fill('Keep this on the phone');
    const question = page.getByRole('dialog', { name: 'Discard changes?' });
    await sheet.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(question).toBeVisible();
    await question.getByRole('button', { name: 'Keep editing' }).click();
    await expect(requestField(sheet)).toHaveValue('Keep this on the phone');
    await sheet.getByRole('button', { name: 'Close', exact: true }).click();
    await question.getByRole('button', { name: 'Discard and close' }).click();
    await expect(sheet).toHaveCount(0);
  });

  test('a sent request opens the Messages list on Your requests, and a refused one stays on the sheet', async ({ page }) => {
    const sheet = await openComposer(page);
    await requestField(sheet).fill('Show me where this went');

    // A refused send keeps the text and does not leave the screen.
    await page.route('**/messages/requests', (route) =>
      route.fulfill({ status: 400, json: { error: { reason: 'The request could not be accepted.' } } }),
    );
    await sheet.getByRole('button', { name: 'Send request' }).click();
    await expect(sheet.getByRole('alert')).toHaveText('The request could not be accepted.');
    await expect(requestField(sheet)).toHaveValue('Show me where this went');
    await expect(page.getByRole('dialog', { name: 'Messages' })).toHaveCount(0);

    // A saved send closes the sheet and shows the request on its tab.
    await page.unroute('**/messages/requests');
    await sheet.getByRole('button', { name: 'Send request' }).click();
    await expect(sheet).toBeHidden();
    const list = page.getByRole('dialog', { name: 'Messages' });
    await expect(list.getByRole('tab', { name: /^Your requests/ })).toHaveAttribute('aria-selected', 'true');
    await expect(list.getByRole('button', { name: sentRequest })).toContainText('Show me where this went');
  });
});

/** Read the board again after a request was sent from the CLI, and open the list on its requests. */
async function openSentRequests(page: Page): Promise<void> {
  await readBoardAfterReset(page);
  await openMessageList(page);
  await messageList(page).getByRole('tab', { name: /^Your requests/ }).click();
  await expect(listRow(page, sentRequest)).toBeVisible();
}
