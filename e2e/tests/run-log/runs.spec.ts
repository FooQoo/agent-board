import { expect, noteField, openCard, QUEUE_PROJECT, runLog, runNow, test } from '../../helpers/agent-run';

// What the run log shows of a run's course, on the shared fake `claude` (docs/dev/concepts/fake-agents.md): the work
// of a subagent folded under its call, a run that a person stops and resumes behind a separator, and a run that has
// to wait for its agent. A log shows the agent's words only once its turn goes on, so a script that holds right after
// a line is waited on by its mark, not by the line.

test('a subagent call is one section whose messages and tool calls open on request', async ({ page, runBoard }) => {
  runBoard.fake.useScript('subagent');
  const title = 'Ask a subagent';
  runBoard.addCard(title);
  // The script ends its turn without waiting for a note, so the run is not live for long.
  const dialog = await runNow(page, runBoard, title, { greeting: false, live: false });
  await expect(dialog.getByText('The subagent is done.')).toBeVisible();

  const section = dialog.getByRole('button', { name: /^Subagent/ });
  await expect(section).toBeVisible();
  await expect(section).toHaveAttribute('aria-expanded', 'false');
  // The subagent's own lines are folded under its call until the section is opened.
  await expect(dialog.getByText('The subagent is looking.')).toHaveCount(0);
  await section.click();
  await expect(section).toHaveAttribute('aria-expanded', 'true');
  await expect(dialog.getByText('The subagent is looking.')).toBeVisible();
  await section.click();
  await expect(dialog.getByText('The subagent is looking.')).toHaveCount(0);
});

test('a stopped run says so in the log, and Resume goes on behind a separator for run 2', async ({ page, runBoard }) => {
  runBoard.fake.useScript('stop-and-resume');
  const title = 'Stop and resume';
  runBoard.addCard(title);
  // The script says "Working." and holds, so the log shows no line yet: wait on the mark it leaves.
  const dialog = await runNow(page, runBoard, title, { greeting: false });
  await expect.poll(() => runBoard.fake.hasMark('working')).toBe(true);
  await dialog.getByRole('button', { name: 'Stop the run' }).click();
  await expect(runLog(page)).toHaveCount(0);

  // The card stays in Doing with the saved session, and its log offers Resume with the reason.
  await openCard(page, new RegExp(title), 'Doing');
  await page.getByRole('button', { name: 'Execution log' }).click();
  const again = runLog(page);
  await expect(again.getByText('You stopped this run.')).toBeVisible();
  await expect(noteField(again)).toHaveCount(0);
  await again.getByRole('button', { name: 'Resume', exact: true }).click();
  await expect(again.getByText('Resumed the session.')).toBeVisible();
  await expect(again.getByText(/Run 2 · resumed/)).toBeVisible();
});

test('a run that has to wait for its agent shows Queued, and starts when the agent is free', async ({ page, runBoard }) => {
  runBoard.fake.useScript('chat-plain');
  // The agent of this project may run one session at a time.
  const first = 'Queue first';
  const second = 'Queue second';
  runBoard.addCard(first, QUEUE_PROJECT);
  runBoard.addCard(second, QUEUE_PROJECT);

  const firstLog = await runNow(page, runBoard, first, { project: QUEUE_PROJECT });
  await page.keyboard.press('Escape');
  await expect(firstLog).toHaveCount(0);

  // The second run finds the agent busy: the log says why, and its button is Queued.
  await openCard(page, new RegExp(second));
  await page.getByRole('button', { name: 'Run now' }).click();
  const queued = runLog(page);
  await expect(queued.getByText(/has reached its limit of 1\./)).toBeVisible();
  await expect(queued.getByRole('button', { name: 'Queued' })).toBeDisabled();
  await page.keyboard.press('Escape');
  await expect(queued).toHaveCount(0);

  // Stopping the first run frees the agent, and the queued one starts in its place.
  await openCard(page, new RegExp(first), 'Doing');
  await page.getByRole('button', { name: 'Execution log' }).click();
  await runLog(page).getByRole('button', { name: 'Stop the run' }).click();
  await expect(runLog(page)).toHaveCount(0);
  await openCard(page, new RegExp(second), 'Doing');
  await page.getByRole('button', { name: 'Execution log' }).click();
  await expect(runLog(page).getByText('Ready for instructions.')).toBeVisible();
  await expect(noteField(runLog(page))).toBeVisible();
});
