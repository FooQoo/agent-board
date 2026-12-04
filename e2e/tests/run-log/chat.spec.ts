import { writeFileSync } from 'node:fs';
import path from 'node:path';
import type { Locator } from '@playwright/test';
import { expect, noteField, openCard, RUN_PROJECT, runLog, runNow, sendButton, test } from '../../helpers/agent-run';

// The run log is a chat with the running agent. The shared fake `claude` plays the agent through the script
// `chat-plain` (it greets, reads a file, waits for a note, answers it, and ends its turn; a launch that resumes the
// session greets as resumed and ends) or `chat-many` (a long log), so the specs reach the real server paths: the live
// delivery of a note, the resume of a saved session, and the notes of the card with their delivery. Every test adds
// the card it runs, so none relies on a run of another. Each test runs at a desktop and a phone width.

const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgaPj/HwAEggJ/59habAAAAABJRU5ErkJggg==',
  'base64',
);

for (const device of ['desktop', 'phone'] as const) {
  test.describe(device, () => {
    if (device === 'phone') test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

    /** Types `text` into the log's field and sends it: Enter on a PC, the Send button on a phone. */
    async function sendNote(dialog: Locator, text: string): Promise<void> {
      await noteField(dialog).fill(text);
      if (device === 'desktop') await noteField(dialog).press('Enter');
      else await sendButton(dialog).click();
    }

    test('a note sent to a live run shows as a bubble delivered live, and the agent answers it', async ({ page, runBoard }) => {
      runBoard.fake.useScript('chat-plain');
      const title = `Live note ${device}`;
      runBoard.addCard(title);
      const dialog = await runNow(page, runBoard, title);
      const box = noteField(dialog);
      if (device === 'desktop') {
        // Shift+Enter adds a line and Enter sends.
        await box.fill('Please use the new API.');
        await box.press('Shift+Enter');
        await box.pressSequentially('Thanks.');
        await expect(box).toHaveValue('Please use the new API.\nThanks.');
        await box.press('Enter');
      } else {
        // Enter adds a line on a phone; the button sends.
        await box.fill('Please use the new API.');
        await box.press('Enter');
        await box.pressSequentially('Thanks.');
        await expect(box).toHaveValue('Please use the new API.\nThanks.');
        await sendButton(dialog).click();
      }
      // Each note is a bubble; the key attribute is all that marks one, since a bubble has no role or name.
      const bubble = dialog.locator('[data-note-key]').filter({ hasText: 'Please use the new API.' });
      await expect(bubble).toBeVisible();
      await expect(bubble.getByText(/Delivered live|Seen by the agent/)).toBeVisible();
      await expect(dialog.getByText('Got your note.')).toBeVisible();
      await expect(box).toHaveValue('');
    });

    test('after its turn ends, Resume goes on in the same log, behind a separator for run 2', async ({ page, runBoard }) => {
      runBoard.fake.useScript('chat-plain');
      const title = `Resume ${device}`;
      runBoard.addCard(title);
      const dialog = await runNow(page, runBoard, title);
      await sendNote(dialog, 'Finish up.');
      await expect(dialog.getByText('Got your note.')).toBeVisible();
      // The run ends after its turn; its session was saved, so the bottom is a Resume button.
      const resume = dialog.getByRole('button', { name: 'Resume', exact: true });
      await expect(resume).toBeVisible();
      await expect(noteField(dialog)).toHaveCount(0);
      await resume.click();
      // The run goes on in the same log: a separator opens run 2, and the message field is back.
      await expect(dialog.getByText('Resumed the session.')).toBeVisible();
      await expect(dialog.getByText(/Run 2 · resumed/)).toBeVisible();
      await expect(dialog.getByText(/Run 1 ·/)).toBeVisible();
    });

    test('scrolled up, the jump button counts the new messages and not the tool calls', async ({ page, runBoard }) => {
      runBoard.fake.useScript('chat-many');
      const title = `Many steps ${device}`;
      runBoard.addCard(title);
      const dialog = await runNow(page, runBoard, title, { greeting: false });
      const log = dialog.getByRole('log');
      // A long log follows its end, so the greeting is far above the rows that are drawn.
      await expect(dialog.getByText('Step 24 done.')).toBeVisible();
      await log.evaluate((el) => {
        el.scrollTop = 0;
        el.dispatchEvent(new Event('scroll'));
      });
      await expect(dialog.getByRole('button', { name: /new message/ })).toHaveCount(0);
      runBoard.fake.signal('go');
      const jump = dialog.getByRole('button', { name: '3 new messages' });
      await expect(jump).toBeVisible();
      await jump.click();
      await expect(dialog.getByText('Step c done.')).toBeVisible();
      await expect(dialog.getByRole('button', { name: /new message/ })).toHaveCount(0);
    });

    test('a picture is attached, sent with the note, and shown in its bubble', async ({ page, runBoard }) => {
      runBoard.fake.useScript('chat-plain');
      const picture = path.join(runBoard.home, `shot-${device}.png`);
      writeFileSync(picture, PNG);
      const title = `Picture ${device}`;
      runBoard.addCard(title);
      const dialog = await runNow(page, runBoard, title);
      // The picker shows a thumbnail, which can be removed again.
      await dialog.getByTestId('composer-picker').setInputFiles(picture);
      const list = dialog.getByRole('list', { name: /attach/i });
      await expect(list).toBeVisible();
      await list.getByRole('button', { name: /Remove/ }).click();
      await expect(list).toHaveCount(0);
      // A drop brings the picture in with its bytes, as the system does.
      await dialog.getByRole('group', { name: 'Note to the run' }).evaluate((group, base64) => {
        const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
        const transfer = new DataTransfer();
        transfer.items.add(new File([bytes], 'shot.png', { type: 'image/png' }));
        group.dispatchEvent(new DragEvent('drop', { dataTransfer: transfer, bubbles: true, cancelable: true }));
      }, PNG.toString('base64'));
      await expect(list).toBeVisible();
      await noteField(dialog).fill('This is the screen.');
      await sendButton(dialog).click();
      const bubble = dialog.locator('[data-note-key]').filter({ hasText: 'This is the screen.' });
      const thumb = bubble.getByRole('button', { name: /shot\.png/ });
      await expect(thumb).toBeVisible();
      // Once the note list is read again, the picture is the one the server stores.
      await expect(thumb.locator('img[src*="/attachments/"]')).toHaveJSProperty('complete', true);
      await expect(bubble.getByText(/Delivered live|Seen by the agent/)).toBeVisible();
    });

    test('a completed card keeps its run log read-only', async ({ page, runBoard }) => {
      runBoard.fake.useScript('chat-plain');
      const title = `Done with run ${device}`;
      const card = runBoard.addCard(title);
      const dialog = await runNow(page, runBoard, title);
      // One note lets the fake finish its turn cleanly.
      await sendNote(dialog, 'Finish up.');
      await expect(dialog.getByText('Got your note.')).toBeVisible();
      await expect(dialog.getByRole('button', { name: 'Resume', exact: true })).toBeVisible();
      await dialog.getByRole('button', { name: 'Close', exact: true }).click();
      runBoard.cli(RUN_PROJECT, 'mv', String(card), 'done', '--actor', 'human');

      await page.goto(runBoard.boardUrl());
      await openCard(page, new RegExp(title), 'Done');
      const logButton = page.getByRole('button', { name: 'Execution log' });
      await expect(logButton).toBeVisible();
      await logButton.click();
      const readOnly = runLog(page);
      await expect(readOnly).toBeVisible();
      await expect(readOnly.getByText('Got your note.')).toBeVisible();
      await expect(noteField(readOnly)).toHaveCount(0);
      await expect(readOnly.getByRole('button', { name: 'Resume' })).toHaveCount(0);
      await expect(readOnly.getByRole('button', { name: 'Run', exact: true })).toHaveCount(0);
      await expect(readOnly.getByRole('button', { name: 'Stop the run' })).toHaveCount(0);

      // Closing the log: on a PC the card's details stayed open behind it; a phone drawer did not.
      await readOnly.getByRole('button', { name: 'Close', exact: true }).click();
      await expect(readOnly).toHaveCount(0);
      const heading = page.getByRole('heading', { name: title });
      if (device === 'desktop') await expect(heading).toBeVisible();
      else await expect(heading).toHaveCount(0);
    });

    test('a completed card that never ran has no Execution log button', async ({ page, runBoard }) => {
      const title = `Done without run ${device}`;
      const card = runBoard.addCard(title);
      runBoard.cli(RUN_PROJECT, 'mv', String(card), 'done', '--actor', 'human');
      await page.goto(runBoard.boardUrl());
      await openCard(page, new RegExp(title), 'Done');
      await expect(page.getByRole('heading', { name: title })).toBeVisible();
      await expect(page.getByRole('button', { name: 'Execution log' })).toHaveCount(0);
    });
  });
}
