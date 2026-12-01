import { expect, test } from '../helpers/fixtures';
import { rapOk, mainProject, mainUrl, nextTaskId, questionJson, resetBoard } from '../helpers/rap';
import { answerDialog, messageList, openMessageList } from '../helpers/answer';
import { resetPreferences } from '../helpers/preferences';
import { waitForSync } from '../helpers/ui';

// In sleep mode an ordinary question is held and hidden from the board; an urgent one opens at once and
// shows its mark and reason above the question.

test.beforeEach(async () => {
  resetBoard(mainProject);
  await resetPreferences();
  rapOk(mainProject, ['mode', 'schedule', '--off']);
  rapOk(mainProject, ['mode', 'sleep']);
});

test.afterEach(() => {
  rapOk(mainProject, ['mode', 'auto']);
  rapOk(mainProject, ['mode', 'sparring']);
});

test('an urgent question reaches the board in sleep mode with its reason', async ({ page }) => {
  const id = nextTaskId(mainProject);
  rapOk(mainProject, ['add', 'Urgent card', '--assignee', 'ai', '--actor', 'human']);
  rapOk(mainProject, [
    'message', 'ask', '--actor', 'ai', '--task', String(id), '--no-wait', '--kind', 'decision',
    '--questions-json', questionJson('Held question about the card?', []),
  ]);
  rapOk(mainProject, [
    'message', 'ask', '--actor', 'ai', '--task', String(id), '--no-wait', '--kind', 'decision',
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
