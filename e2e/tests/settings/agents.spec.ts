import { readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { cliOk, connectFixtureAgent, createEmptyProject, projectId, replaceFileAtomically, workspace } from '../../helpers/cli';
import { lane, notice } from '../../helpers/board-ui';
import { expect, test, type OwnServe, type Page } from '../../helpers/own-serve';
import { openHeaderItem } from '../../helpers/ui';

// The agents of a project in Settings, and the picker that changes the agent of a card in Doing, on the PC and on the
// phone. Every test has a data area and a serve of its own (helpers/own-serve.ts) with one project in it.

const PROJECT = 'Assignment UI';

/** The board of the test's project, and the CLI of it. */
function setup(serve: OwnServe) {
  createEmptyProject(serve.home, PROJECT);
  return {
    path: `/?project=${projectId(PROJECT, serve.home)}`,
    run: (...args: string[]) => cliOk(PROJECT, args, serve.home),
  };
}

/** An AI card in Doing, with the project's fixture agent connected. */
function doingCard(serve: OwnServe, run: ReturnType<typeof setup>['run'], title: string): number {
  const { task } = JSON.parse(run('add', title, '--assignee', 'ai', '--actor', 'human', '--json').stdout) as { task: { id: number } };
  connectFixtureAgent(serve.home, PROJECT);
  run('mv', String(task.id), 'doing', '--actor', 'ai');
  return task.id;
}

/** Registers an agent from Settings, the way a person does, and closes the Agents dialog. */
async function registerAgent(page: Page, name: string): Promise<void> {
  await openHeaderItem(page, 'Settings');
  await page.getByRole('region', { name: 'Agents', exact: true }).getByRole('button', { name: 'Manage' }).click();
  const settings = page.getByRole('dialog', { name: 'Agents', exact: true });
  await settings.getByRole('button', { name: 'Add agent' }).click();
  await settings.getByLabel('Name').fill(name);
  await settings.getByRole('button', { name: 'Save' }).click();
  await expect(settings.getByText(name)).toBeVisible();
  await settings.getByRole('button', { name: 'Close', exact: true }).click();
  // Closing the Agents dialog returns directly to the board without reopening Settings.
  await expect(page.getByRole('dialog')).toHaveCount(0);
}

test('a person can register an agent and reassign a Doing card on the PC', async ({ page, ownServe }) => {
  const { path, run } = setup(ownServe);
  const id = doingCard(ownServe, run, 'Review the release');

  await page.goto(path);
  await registerAgent(page, 'Release reviewer');

  const doing = lane(page, 'Doing');
  const card = doing.getByRole('button', { name: /^#\d+ .*Review the release/ });
  await expect(doing.getByTitle('Agent', { exact: true })).toBeVisible();
  await card.click();
  await page.getByRole('button', { name: 'Change agent · Agent', exact: true }).click();
  await page.getByRole('dialog', { name: 'Change agent' }).getByRole('radio', { name: /Release reviewer/ }).click();
  await expect(page.getByRole('button', { name: 'Change agent · Release reviewer' })).toBeVisible();
  await expect(doing.getByTitle('Release reviewer')).toBeVisible();
  const saved = JSON.parse(run('show', String(id), '--json').stdout).task;
  expect(saved.taskStatus).toBe('doing');
  // The first agent of the project is A-1; the card now has the one registered here.
  expect(saved.agentId).not.toBe('A-1');
});

test('on the phone, the agent of a Doing card is changed from the picker, and the notice can undo it', async ({ page, ownServe }) => {
  const { path, run } = setup(ownServe);
  const id = doingCard(ownServe, run, 'Review the release');
  // The agent is registered on the PC screen, then the page is opened at a phone width.
  await page.goto(path);
  await registerAgent(page, 'Release reviewer');

  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(path);
  await page.getByRole('tab', { name: /^Doing/ }).click();
  const card = page.getByRole('tabpanel', { name: /^Doing/ }).getByRole('article', { name: /Review the release/ });
  await card.getByRole('button', { name: 'Review the release' }).click();
  await page.getByRole('button', { name: 'Change agent · Agent', exact: true }).click();
  const picker = page.getByRole('dialog', { name: 'Change agent' });
  await picker.getByRole('radio', { name: /Release reviewer/ }).click();
  await expect(picker).toBeHidden();
  await expect(notice(page, 'Assigned to Release reviewer')).toBeVisible();
  // The details drawer stays open over the card, and shows the agent on its change button.
  await expect(page.getByRole('button', { name: 'Change agent · Release reviewer' })).toBeVisible();

  // Choosing the first agent again moves it back; the notice goes when it is dismissed.
  await page.getByRole('button', { name: 'Change agent · Release reviewer' }).click();
  await page.getByRole('dialog', { name: 'Change agent' }).getByRole('radio', { name: /^Agent/ }).click();
  await expect(notice(page, 'Assigned to Agent')).toBeVisible();
  await page.getByRole('button', { name: /Assigned to Agent.*Tap to dismiss$/ }).click();
  await expect(notice(page)).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Change agent · Agent', exact: true })).toBeVisible();
  expect(JSON.parse(run('show', String(id), '--json').stdout).task).toMatchObject({ taskStatus: 'doing', agentId: 'A-1' });
});

test('an existing card can use the first agent set up in Settings', async ({ page, ownServe }) => {
  const { path, run } = setup(ownServe);
  const { task } = JSON.parse(run('add', 'Existing AI card', '--assignee', 'ai', '--actor', 'human', '--json').stdout) as { task: { id: number } };
  const folder = workspace(PROJECT, ownServe.home).folder;
  const metadataPath = join(folder, 'tasks', String(task.id), 'task.json');
  const metadata = JSON.parse(readFileSync(metadataPath, 'utf8'));
  replaceFileAtomically(metadataPath, JSON.stringify({ ...metadata, agentId: null }));
  rmSync(join(folder, 'agents.json'));

  await page.goto(path);
  await openHeaderItem(page, 'Settings');
  await page.getByRole('region', { name: 'Agents', exact: true }).getByRole('button', { name: 'Manage' }).click();
  const settings = page.getByRole('dialog', { name: 'Agents', exact: true });
  // Reading the project gives a project without an agent its first agent, so nothing needs setting up.
  await expect(settings.getByRole('button', { name: 'Set up an agent' })).toBeHidden();
  await expect(settings.getByRole('listitem').getByText('Agent', { exact: true })).toBeVisible();
  await expect(settings.getByRole('button', { name: 'Connect', exact: true })).toBeHidden();
  connectFixtureAgent(ownServe.home, PROJECT);
  run('mv', String(task.id), 'doing', '--actor', 'ai');
  run('state', String(task.id), 'running', '--actor', 'ai');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(lane(page, 'Doing').getByTitle('Agent', { exact: true })).toBeVisible();
});
