import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { answerDialog, listRow, messageList, openMessageList } from '../../helpers/answer';
import { fillRequest, openComposer, requestField, sendRequest } from '../../helpers/ask-ai';
import { cliOk, mainHome, mainProject } from '../../helpers/cli';
import { expect, test, type Locator, type Page } from '../../helpers/fixtures';
import { messagesOf, openFreshBoard } from '../../helpers/questions';
import { readBoardAfterReset } from '../../helpers/ui';

// The pictures that travel with a request: attached from the picker, a paste, or a drop, removed again, kept when a
// send is refused, and shown in the request's detail from the message attachment route. Each test starts from the
// reset board.

const png = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgaPj/HwAEggJ/59habAAAAABJRU5ErkJggg==',
  'base64',
);
const image = (name: string) => ({ name, mimeType: 'image/png', buffer: png });

/** Attaches a picture with the Image button: the file chooser it opens is the picker. */
async function pick(page: Page, dialog: Locator, name: string): Promise<void> {
  const chooser = page.waitForEvent('filechooser');
  await dialog.getByRole('button', { name: 'Image', exact: true }).click();
  await (await chooser).setFiles(image(name));
  await expect(dialog.getByRole('button', { name: `Remove ${name}` })).toBeVisible();
}

test.beforeEach(async ({ page }) => {
  await openFreshBoard(page);
});

test('images attach from the picker, a paste, and a drop, and are removed one by one', async ({ page }) => {
  const dialog = await openComposer(page);
  await fillRequest(dialog, 'Investigate image request');
  await pick(page, dialog, 'picked.png');

  await requestField(dialog).evaluate((element, base64) => {
    const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
    const data = new DataTransfer();
    data.items.add(new File([bytes], 'pasted.png', { type: 'image/png' }));
    element.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
  }, png.toString('base64'));
  await expect(dialog.getByRole('button', { name: 'Remove pasted.png' })).toBeVisible();

  // The drop lands on the dialog's body, the region named like the dialog.
  await dialog.getByRole('region', { name: 'Ask AI' }).evaluate((element, base64) => {
    const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
    const data = new DataTransfer();
    data.items.add(new File([bytes], 'dropped.png', { type: 'image/png' }));
    element.dispatchEvent(new DragEvent('drop', { dataTransfer: data, bubbles: true, cancelable: true }));
  }, png.toString('base64'));
  await expect(dialog.getByRole('button', { name: 'Remove dropped.png' })).toBeVisible();

  const removers = dialog.getByRole('button', { name: /^Remove .*\.png$/ });
  await expect(removers).toHaveCount(3);
  await dialog.getByRole('button', { name: 'Remove pasted.png' }).click();
  await expect(removers).toHaveCount(2);
  await sendRequest(dialog);
});

test('an image alone enables sending, and the missing text is asked for', async ({ page }) => {
  const dialog = await openComposer(page);
  await pick(page, dialog, 'only.png');
  const send = dialog.getByRole('button', { name: 'Send request' });
  await expect(send).toBeEnabled();
  await send.click();
  await expect(dialog.getByRole('alert')).toHaveText('Enter your request.');
  await expect(dialog).toBeVisible();
});

test('a refused send keeps the API reason, the text, and the images', async ({ page }) => {
  const dialog = await openComposer(page);
  await fillRequest(dialog, 'Keep my request');
  await pick(page, dialog, 'kept.png');
  await page.route('**/messages/requests', (route) =>
    route.fulfill({ status: 400, json: { error: { reason: 'The request could not be accepted.' } } }),
  );
  await dialog.getByRole('button', { name: 'Send request' }).click();
  await expect(dialog.getByRole('alert')).toHaveText('The request could not be accepted.');
  await expect(requestField(dialog)).toHaveValue('Keep my request');
  await expect(dialog.getByRole('button', { name: 'Remove kept.png' })).toBeVisible();
});

test('an image alone also counts as something to lose when the form is closed', async ({ page }) => {
  const dialog = await openComposer(page);
  await pick(page, dialog, 'only.png');
  await dialog.getByRole('button', { name: 'Close', exact: true }).click();
  const question = page.getByRole('dialog', { name: 'Discard changes?' });
  await expect(question).toBeVisible();
  await question.getByRole('button', { name: 'Keep editing' }).click();
  await expect(dialog.getByRole('button', { name: 'Remove only.png' })).toBeVisible();
  await dialog.getByRole('button', { name: 'Close', exact: true }).click();
  await question.getByRole('button', { name: 'Discard and close' }).click();
  await expect(dialog).toHaveCount(0);
});

test('the pictures sent with a request show in its detail from the message attachment route', async ({ page }) => {
  const picture = path.join(mainHome(), 'login.png');
  writeFileSync(picture, png);
  cliOk(mainProject, ['message', 'send', '--actor', 'human', '--text=The login page looks like this:\n\n![login](attachments/login.png)', '--image', picture]);
  await readBoardAfterReset(page);

  const [request] = messagesOf('request');
  await openMessageList(page);
  await messageList(page).getByRole('tab', { name: /^Your requests/ }).click();
  await listRow(page, /^Request You → AI/).click();

  const shown = answerDialog(page).getByRole('img', { name: 'login' });
  await expect(shown).toBeVisible();
  await expect(shown).toHaveAttribute('src', new RegExp(`/messages/${request.id}/attachments/login\\.png$`));
  await expect.poll(() => shown.evaluate((element) => (element as HTMLImageElement).naturalWidth)).toBeGreaterThan(0);
  await expect(answerDialog(page).getByRole('button', { name: 'Withdraw' })).toBeVisible();
});
