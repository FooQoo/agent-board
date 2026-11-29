import { expect, test } from '../helpers/fixtures';
import { agpjOk, mainProject, mainUrl, nextTaskId, questionJson, resetBoard } from '../helpers/agpj';
import { answerDialog, messageList, openMessageList } from '../helpers/answer';
import { resetPreferences } from '../helpers/preferences';
import { waitForSync } from '../helpers/ui';

// In sleep mode an ordinary question is held and hidden from the board; an urgent one opens at once and
// shows its mark and reason above the question.

test.beforeEach(async () => {
  resetBoard(mainProject);
  await resetPreferences();
  agpjOk(mainProject, ['mode', 'schedule', '--off']);
  agpjOk(mainProject, ['mode', 'sleep']);
});

test.afterEach(() => {
  agpjOk(mainProject, ['mode', 'auto']);
  agpjOk(mainProject, ['mode', 'sparring']);
});

test('an urgent question reaches the board in sleep mode with its reason', async ({ page }) => {
  const id = nextTaskId(mainProject);
  agpjOk(mainProject, ['add', 'Urgent card', '--assignee', 'ai', '--actor', 'human']);
  agpjOk(mainProject, [
    'message', 'ask', '--actor', 'ai', '--task', String(id), '--no-wait',
    '--questions-json', questionJson('Held question about the card?', []),
  ]);
  agpjOk(mainProject, [
    'message', 'ask', '--actor', 'ai', '--task', String(id), '--no-wait',
    '--urgent', '--reason', 'Deletes the production data for good.',
    '--questions-json', questionJson('Delete the production data?', []),
  ]);
  await page.goto(mainUrl());
  await waitForSync(page);
  const list = await openMessageList(page);
  await expect(list).toBeVisible();
  await expect(messageList(page).getByRole('button', { name: /Held question about the card/ })).toHaveCount(0);
  await messageList(page).getByRole('button', { name: /Delete the production data/ }).click();
  const dialog = answerDialog(page);
  await expect(dialog.getByText('Urgent', { exact: true })).toBeVisible();
  await expect(dialog.getByText('Deletes the production data for good.')).toBeVisible();
});
