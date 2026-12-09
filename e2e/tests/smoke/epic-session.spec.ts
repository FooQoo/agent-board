import { mkdtempSync, rmSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { installFakeAgents, type FakeAgents } from '../../helpers/agents/install.mjs';
import { answerButton, sendAnswer } from '../../helpers/answer';
import { closeMessages } from '../../helpers/answer-flow';
import {
  cliBinary,
  cliOk,
  connectFixtureAgent,
  createEmptyProject,
  makeHome,
  projectId,
  removeHome,
  startServe,
  stopServe,
  workspace,
  type Serve,
} from '../../helpers/cli';
import { readProjectDocument, writeProjectDocument } from '../../helpers/project-row';
import { expect, test } from '../../helpers/fixtures';
import { openHeaderItem, waitForSync } from '../../helpers/ui';

// One session runs an epic to completion, in one ordered smoke spec, on the shared fake `claude` and the script
// `epic-session` (see docs/dev/concepts/fake-agents.md). The epic has two cards in two waves. A person sends the
// epic to Todo and runs it from a card; the one session does the first card, takes up the second only after the
// first is Done, and asks a question on it, which the person answers on screen. The run belongs to the epic: every
// card of it opens the same log, the fake is launched once, and the epic is complete when both cards are Done.
test.use({ dropPlanPart: false });

const PROJECT = 'Epic session flow';
const EPIC = 'OUTLINE';
const EPIC_NAME = 'Outline';
const FIRST = 'Draft the outline';
const SECOND = 'Publish the outline';

let home: string;
let fakeDir: string;
let fake: FakeAgents;
let serve: Serve;

const cli = (...args: string[]) => cliOk(PROJECT, args, home);

/** A Backlog card of the epic with one acceptance condition, as a planning session files it; returns its number. */
function addPlannedCard(title: string, condition: string): number {
  const description = `---\nacceptance:\n  - id: AC-1\n    text: "${condition}"\n    done: false\n---\n\n${title}.\n`;
  const out = cli('add', title, '--backlog', '--epic', EPIC, '--json', `--desc=${description}`);
  return (JSON.parse(out.stdout) as { task: { id: number } }).task.id;
}

test.beforeAll(async () => {
  test.setTimeout(180_000);
  home = makeHome('smoke-epic-session');
  fakeDir = mkdtempSync(path.join(os.tmpdir(), 'agent-board-e2e-epic-session-'));
  fake = installFakeAgents(fakeDir, { binary: cliBinary() });
  createEmptyProject(home, PROJECT);
  // The first card registers the project's first agent; its tool is the fake `claude`, as Settings would set it.
  cli('add', 'Seed', '--assignee', 'ai', '--actor', 'human');
  connectFixtureAgent(home, PROJECT);
  const agentsFile = workspace(PROJECT, home).folder;
  const agents = JSON.parse(readProjectDocument(agentsFile, 'agents') ?? '{}');
  for (const agent of agents.agents) agent.tool = 'claude-code';
  writeProjectDocument(agentsFile, 'agents', JSON.stringify(agents));
  serve = await startServe(home, 0, { env: fake.env });
});

test.afterAll(async () => {
  await stopServe(serve);
  if (home) removeHome(home);
  if (fakeDir) rmSync(fakeDir, { recursive: true, force: true });
});

test('one session runs an epic through its waves, asks a question, and completes the epic', async ({ page }) => {
  test.setTimeout(120_000);
  fake.reset();
  fake.useScript('epic-session');

  cli('epic', 'add', EPIC, '--name', EPIC_NAME, '--actor', 'human');
  const first = addPlannedCard(FIRST, 'The outline is drafted.');
  const second = addPlannedCard(SECOND, 'The outline is published.');
  // The first card is wave 1 and the second is wave 2, so the second starts only when the first is Done.
  cli('epic', 'edit', EPIC, '--waves', String(first), String(second));

  await page.goto(new URL(`/?project=${projectId(PROJECT, home)}`, serve.url).href);
  await waitForSync(page);

  const lane = (name: string) => page.getByRole('region', { name });
  const details = page.getByRole('complementary', { name: 'Task details' });
  const card = (title: string) => new RegExp(title);
  // The card is narrow beside the next lane and its epic label can sit at its center, so press near the corner.
  const openCard = async (laneName: string, title: string) => {
    await lane(laneName).getByRole('button', { name: card(title) }).click({ position: { x: 12, y: 12 } });
    await expect(details.getByRole('heading', { level: 2 })).toContainText(title);
  };

  await test.step('a person sends the epic to Todo with both cards', async () => {
    const backlog = lane('Backlog');
    await expect(backlog.getByRole('button', { name: card(FIRST) })).toBeVisible();
    await backlog.getByRole('button', { name: 'Select cards to send to Todo' }).click();
    // A card of an epic has no checkbox: the send takes its whole epic, so pressing a card picks the epic.
    await backlog.getByRole('button', { name: card(FIRST) }).click({ position: { x: 12, y: 12 } });
    await backlog.getByRole('button', { name: 'Send to Todo (2)' }).click();
    await expect(lane('Todo').getByRole('button', { name: card(FIRST) })).toBeVisible();
    await expect(lane('Todo').getByRole('button', { name: card(SECOND) })).toBeVisible();
  });

  await test.step('running the epic from its first card opens the epic\'s log', async () => {
    await openCard('Todo', FIRST);
    await details.getByRole('button', { name: 'Run epic' }).click();
    // The session starts with the epic's first card, whichever card the run was started from.
    const log = page.getByRole('dialog', { name: /Run log/ });
    await expect(log.getByText(new RegExp(`Starting the epic with card #${first} of wave 1\\.`))).toBeVisible();
    await expect.poll(() => fake.hasMark('wave-1-done')).toBe(true);
    await log.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(log).toBeHidden();
  });

  await test.step('the first card goes Done by itself while the second, in the later wave, waits in Todo', async () => {
    // The board hands the session the cards in wave order and the session works through them; the fake follows that order.
    await expect(lane('Done').getByRole('button', { name: card(FIRST) })).toBeVisible({ timeout: 30_000 });
    await expect(lane('Todo').getByRole('button', { name: card(SECOND) })).toBeVisible();
    await expect(lane('Doing').getByRole('button', { name: card(SECOND) })).toHaveCount(0);
  });

  await test.step('the run belongs to the epic: the waiting card opens the same log, not a button to run it', async () => {
    await openCard('Todo', SECOND);
    await expect(details.getByRole('button', { name: 'Run epic' })).toHaveCount(0);
    await details.getByRole('button', { name: 'Execution log' }).click();
    // The log is the epic's: it is the one the first card's run started, with its first line.
    const log = page.getByRole('dialog', { name: /Run log/ });
    await expect(log.getByText(new RegExp(`Starting the epic with card #${first} of wave 1\\.`))).toBeVisible();
    await log.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(log).toBeHidden();
  });

  await test.step('once the session takes up the second card, it is Running in Doing and asks a question', async () => {
    fake.signal('wave-2');
    await expect.poll(() => fake.hasMark('wave-2-started')).toBe(true);
    await expect(lane('Doing').getByRole('button', { name: card(SECOND) })).toBeVisible();
    await expect(answerButton(page, second)).toBeVisible();
    await expect(lane('Done').getByRole('button', { name: card(SECOND) })).toHaveCount(0);
  });

  await test.step('answering on screen lets the same session finish, and the second card goes Done', async () => {
    await sendAnswer(page, second, { choice: 'The website' });
    await closeMessages(page);
    await expect(lane('Done').getByRole('button', { name: card(SECOND) })).toBeVisible({ timeout: 30_000 });
    await expect(lane('Doing').getByRole('button', { name: card(SECOND) })).toHaveCount(0);
    // One launch served the whole epic: no session was started for a card.
    expect(fake.launches('claude')).toHaveLength(1);
    expect(fake.launches('claude')[0].resumed).toBe(false);
  });

  await test.step('the epic is complete once both of its cards are Done', async () => {
    await openHeaderItem(page, 'Epics');
    const row = page.getByRole('list', { name: 'Epics in this project' }).getByRole('listitem').filter({ hasText: EPIC_NAME });
    await expect(row).toContainText('Complete');
    await page.getByRole('button', { name: 'Back to board' }).click();
    await expect(lane('Todo')).toBeVisible();
  });
});
