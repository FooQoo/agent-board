import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from '../helpers/fixtures';
import {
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
} from '../helpers/cli';
import { openHeaderItem } from '../helpers/ui';

// Verifies the shared single-modal / single-drawer switching rule across PC desktop, tablet, and phone:
// opening a replacement modal or drawer closes the previous one (including live run logs), closing it
// returns directly to the board without reopening the previous screen, unsaved input is protected, and
// a running agent keeps working when its log is closed so the log can be reopened later.
test.describe.configure({ mode: 'serial' });

const PROJECT = 'Switching';

let home: string;
let serve: Serve;
let savedPath: string | undefined;

function writeFakeClaude(bin: string) {
  const script = `#!/bin/sh
IFS= read -r first
printf '%s\\n' '{"type":"system","subtype":"init","session_id":"switch-session"}'
printf '%s\\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"Live switching session ready."}]}}'
printf '%s\\n' '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"pl1","name":"Read","input":{"file_path":"README.md"}}]}}'
printf '%s\\n' '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"pl1","content":"ok"}]}}'
IFS= read -r second
printf '%s\\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"Follow-up received."}]}}'
printf '%s\\n' '{"type":"result","subtype":"success","session_id":"switch-session","result":"ok"}'
cat > /dev/null
`;
  const file = path.join(bin, 'claude');
  writeFileSync(file, script);
  chmodSync(file, 0o755);
}

const cli = (...args: string[]) => cliOk(PROJECT, args, home);

test.beforeAll(async () => {
  test.setTimeout(180_000);
  home = makeHome('modal-switching');
  const bin = path.join(home, 'bin');
  mkdirSync(bin);
  writeFakeClaude(bin);
  savedPath = process.env.PATH;
  process.env.PATH = `${bin}:${savedPath ?? ''}`;
  createEmptyProject(home, PROJECT);
  cli('add', 'PC switching task', '--assignee', 'ai', '--actor', 'human');
  cli('add', 'Phone switching task', '--assignee', 'ai', '--actor', 'human');
  connectFixtureAgent(home, PROJECT);
  const agentsFile = path.join(workspace(PROJECT, home).folder, 'agents.json');
  const agents = JSON.parse(readFileSync(agentsFile, 'utf8'));
  for (const agent of agents.agents) agent.tool = 'claude-code';
  writeFileSync(agentsFile, JSON.stringify(agents));
  serve = await startServe(home);
});

test.afterAll(async () => {
  await stopServe(serve);
  process.env.PATH = savedPath;
  if (home) removeHome(home);
});

const boardUrl = () => new URL(`/?project=${projectId(PROJECT, home)}`, serve.url).href;

test('PC desktop switches modals cleanly, protects unsaved input, restores focus, and keeps live runs alive', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(boardUrl());

  // 1. Settings -> Color theme / Notifications / Agents replace Settings and never reopen it on close.
  const menu = page.getByRole('button', { name: 'Menu', exact: true });
  await openHeaderItem(page, 'Settings');
  await expect(page.getByRole('dialog', { name: 'Settings', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Change', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(1);
  await expect(page.getByRole('dialog', { name: 'Color theme', exact: true })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(menu).toBeFocused();

  await openHeaderItem(page, 'Settings');
  await page.getByRole('button', { name: 'Notification settings' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(1);
  await expect(page.getByRole('dialog', { name: 'Notifications', exact: true })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(menu).toBeFocused();

  await openHeaderItem(page, 'Settings');
  await page.getByRole('region', { name: 'Agents', exact: true }).getByRole('button', { name: 'Manage' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(1);
  const agents = page.getByRole('dialog', { name: 'Agents', exact: true });
  await expect(agents).toBeVisible();
  await expect.poll(() => page.evaluate(() => !!document.activeElement?.closest('[role="dialog"]'))).toBe(true);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(menu).toBeFocused();

  // 2. Dirty Ask AI opens Discard confirmation alone, preserves input on Keep editing, and closes on Discard.
  const askButton = page.getByRole('button', { name: 'Ask AI', exact: true });
  await askButton.click();
  const ask = page.getByRole('dialog', { name: 'Ask AI', exact: true });
  await expect(ask).toBeVisible();
  await ask.getByRole('textbox').fill('Unsaved PC request');
  await page.keyboard.press('Escape');
  const confirm = page.getByRole('dialog', { name: 'Discard changes?', exact: true });
  await expect(confirm).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(1);
  await confirm.getByRole('button', { name: 'Keep editing', exact: true }).click();
  await expect(ask).toBeVisible();
  await expect(ask.getByRole('textbox')).toHaveValue('Unsaved PC request');
  await page.keyboard.press('Escape');
  await expect(confirm).toBeVisible();
  await confirm.getByRole('button', { name: 'Discard and close', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(askButton).toBeFocused();

  // 3. Start a live run on a card, close the run log, verify the agent keeps running, and reopen the log.
  await page.getByRole('button', { name: /PC switching task/ }).first().click();
  await page.getByRole('button', { name: 'Execution log' }).click();
  const log = page.getByRole('dialog', { name: /Run log/ });
  await expect(log).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(1);
  await log.getByRole('button', { name: 'Run', exact: true }).click();
  await expect(log.getByText('Live switching session ready.')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  // Focus returns to an operable board control, and the card stays Running on the board.
  await expect.poll(() => page.evaluate(() => document.activeElement?.tagName)).toBe('BUTTON');
  await page.getByRole('button', { name: /PC switching task/ }).first().click();
  await page.getByRole('button', { name: 'Execution log' }).click();
  await expect(log).toBeVisible();
  await expect(log.getByText('Live switching session ready.')).toBeVisible();
  await expect(log.getByRole('textbox', { name: 'Note to the run' })).toBeVisible();
  await log.getByRole('button', { name: 'Stop the run' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

async function navTap(page: Page, name: string | RegExp) {
  // The open sheet marks the page behind it aria-hidden, so find the bar button by class and label.
  await page.locator('[data-phone-nav-bar] button', { hasText: name }).click();
}

for (const [label, viewport] of [
  ['phone', { width: 390, height: 844 }],
  ['narrow tablet', { width: 767, height: 1024 }],
] as const) {
  test(`${label} drawers switch cleanly from live run logs, protect unsaved input, and reopen the live log`, async ({
    page,
  }) => {
    await page.setViewportSize(viewport);
    await page.goto(boardUrl());

    // Open card detail (Todo on first run, Doing once the run is already live) and open its run log sheet.
    const tabName = label === 'phone' ? /^Todo/ : /^Doing/;
    await page.getByRole('tab', { name: tabName }).click();
    await page.getByRole('button', { name: /Phone switching task/ }).first().click();
    const detail = page.getByRole('dialog');
    await expect(detail).toBeVisible();
    await detail.getByRole('button', { name: 'Execution log' }).click();
    const log = page.getByRole('dialog', { name: /Run log/ });
    await expect(log).toBeVisible();
    await expect(page.getByRole('dialog')).toHaveCount(1);
    if (label === 'phone') {
      await log.getByRole('button', { name: 'Run', exact: true }).click();
    }
    await expect(log.getByText('Live switching session ready.')).toBeVisible();

    // Switch from the live run log sheet to Messages via the bottom navigation bar.
    await navTap(page, /^Messages/);
    await expect(page.getByRole('dialog', { name: 'Messages' })).toBeVisible();
    await expect(page.getByRole('dialog')).toHaveCount(1);

    // Switch to Ask AI, type unsaved text, tap Settings -> Discard confirmation protects the text.
    await navTap(page, /^Ask/);
    const ask = page.getByRole('dialog', { name: 'Ask AI' });
    await expect(ask).toBeVisible();
    await expect(page.getByRole('dialog')).toHaveCount(1);
    await ask.getByRole('textbox').fill('Unsaved phone request');

    await navTap(page, 'Settings');
    const confirm = page.getByRole('dialog', { name: 'Discard changes?' });
    await expect(confirm).toBeVisible();
    await expect(page.getByRole('dialog')).toHaveCount(1);
    await confirm.getByRole('button', { name: 'Keep editing' }).click();
    await expect(ask).toBeVisible();
    await expect(ask.getByRole('textbox')).toHaveValue('Unsaved phone request');

    await navTap(page, 'Settings');
    await expect(confirm).toBeVisible();
    await confirm.getByRole('button', { name: 'Discard and close' }).click();
    const settings = page.getByRole('dialog', { name: 'Settings' });
    await expect(settings).toBeVisible();
    await expect(page.getByRole('dialog')).toHaveCount(1);

    // Open Color theme from Settings (closes Settings), switch dark theme, then close back to board.
    await settings.getByRole('button', { name: 'Change', exact: true }).click();
    const theme = page.getByRole('dialog', { name: 'Color theme' });
    await expect(theme).toBeVisible();
    await expect(page.getByRole('dialog')).toHaveCount(1);
    await theme.getByRole('radio', { name: 'Dark Blue', exact: true }).click();
    await theme.getByRole('button', { name: 'Close', exact: true }).click();
    // Closing Color theme returns directly to the board without reopening Settings.
    await expect(page.getByRole('dialog')).toHaveCount(0);

    // Reopen the running card's detail drawer and execution log: the live run kept going!
    await page.getByRole('tab', { name: /^Doing/ }).click();
    await page.getByRole('button', { name: /Phone switching task/ }).first().click();
    await page.getByRole('dialog').getByRole('button', { name: 'Execution log' }).click();
    await expect(log).toBeVisible();
    await expect(log.getByText('Live switching session ready.')).toBeVisible();
    await expect(log.getByRole('textbox', { name: 'Note to the run' })).toBeVisible();

    if (label === 'narrow tablet') {
      await log.getByRole('button', { name: 'Stop the run' }).click();
      await expect(page.getByRole('dialog')).toHaveCount(0);
    } else {
      await navTap(page, /^Board/);
      await expect(page.getByRole('dialog')).toHaveCount(0);
    }
  });
}
