import { chmodSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { Page } from '@playwright/test';
import { expect, test } from '../helpers/fixtures';
import {
  connectFixtureAgent,
  createEmptyProject,
  makeHome,
  projectId,
  rapOk,
  removeHome,
  startServe,
  stopServe,
  workspace,
  type Serve,
} from '../helpers/rap';

// The run log is a chat with the running agent. A stand-in `claude` on PATH plays the agent, so the
// specs reach the real server paths: the live delivery of a note, the resume of a saved session, and the
// notes of the card with their delivery.
test.describe.configure({ mode: 'serial' });

const PROJECT = 'Chat';
const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgaPj/HwAEggJ/59habAAAAABJRU5ErkJggg==',
  'base64',
);

let home: string;
let state: string;
let serve: Serve;
let savedPath: string | undefined;

/**
 * The stand-in provider. `mode` (a file in the state folder) says how the run goes:
 * - `plain`: greets, waits for a note on stdin, answers it, then ends the turn;
 * - `many`: writes 24 steps, waits for the file `go`, writes 3 more steps and ends the turn;
 * - `nosession`: greets, waits for the file `go`, and ends the turn with a session nobody can resume.
 * A start with `--resume` greets as a resumed session and ends its turn.
 */
function writeFakeClaude(bin: string, out: string) {
  const step = (id: string, n: string) =>
    [
      `printf '%s\\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"Step '${n}' done."}]}}'`,
      `printf '%s\\n' '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"'${id}'","name":"Read","input":{"file_path":"src/file'${n}'.ts"}}]}}'`,
      `printf '%s\\n' '{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"'${id}'","content":"ok"}]}}'`,
    ].join('\n');
  const script = `#!/bin/sh
OUT="${out}"
MODE=$(cat "$OUT/mode" 2>/dev/null || echo plain)
case "$*" in *--resume*) RESUMED=1 ;; *) RESUMED=0 ;; esac
IFS= read -r first
if [ "$MODE" = nosession ] && [ "$RESUMED" = 0 ]; then
  printf '%s\\n' '{"type":"system","subtype":"init"}'
else
  printf '%s\\n' '{"type":"system","subtype":"init","session_id":"chat-session"}'
fi
if [ "$RESUMED" = 1 ]; then
  printf '%s\\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"Resumed the session."}]}}'
  printf '%s\\n' '{"type":"result","subtype":"success","session_id":"chat-session","result":"ok"}'
  cat > /dev/null
  exit 0
fi
printf '%s\\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"Ready for instructions."}]}}'
if [ "$MODE" = many ]; then
  i=1
  while [ $i -le 24 ]; do
    n=$i
${step('m$n', '$n')}
    i=$((i+1))
  done
  while [ ! -f "$OUT/go" ]; do sleep 0.1; done
  for n in a b c; do
${step('x$n', '$n')}
  done
  printf '%s\\n' '{"type":"result","subtype":"success","session_id":"chat-session","result":"ok"}'
  cat > /dev/null
  exit 0
fi
if [ "$MODE" = nosession ]; then
  while [ ! -f "$OUT/go" ]; do sleep 0.1; done
  printf '%s\\n' '{"type":"result","subtype":"success","result":"ok"}'
  cat > /dev/null
  exit 0
fi
IFS= read -r second
printf '%s\\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"Got your note."}]}}'
printf '%s\\n' '{"type":"result","subtype":"success","session_id":"chat-session","result":"ok"}'
cat > /dev/null
`;
  const file = path.join(bin, 'claude');
  writeFileSync(file, script);
  chmodSync(file, 0o755);
}

const cli = (...args: string[]) => rapOk(PROJECT, args, home);

function addCard(title: string): number {
  const added = JSON.parse(cli('add', title, '--assignee', 'ai', '--actor', 'human', '--json').stdout);
  return added.task.id as number;
}

function setMode(mode: 'plain' | 'many' | 'nosession') {
  writeFileSync(path.join(state, 'mode'), mode);
  // `many` waits for this file; a spec creates it when the agent may go on.
  rmSync(path.join(state, 'go'), { force: true });
}

test.beforeAll(async () => {
  test.setTimeout(180_000);
  home = makeHome('run-log-chat');
  state = path.join(home, 'state');
  const bin = path.join(home, 'bin');
  mkdirSync(state);
  mkdirSync(bin);
  writeFakeClaude(bin, state);
  savedPath = process.env.PATH;
  process.env.PATH = `${bin}:${savedPath ?? ''}`;
  createEmptyProject(home, PROJECT);
  cli('add', 'Seed', '--assignee', 'ai', '--actor', 'human');
  connectFixtureAgent(home, PROJECT);
  const agentsFile = path.join(workspace(PROJECT, home).folder, 'agents.json');
  const agents = JSON.parse(readFileSync(agentsFile, 'utf8'));
  for (const agent of agents.agents) agent.tool = 'claude-code';
  writeFileSync(agentsFile, JSON.stringify(agents));
  writeFileSync(path.join(home, 'shot.png'), PNG);
  serve = await startServe(home);
});

test.afterAll(async () => {
  await stopServe(serve);
  process.env.PATH = savedPath;
  if (home) removeHome(home);
});

const boardUrl = () => new URL(`/?project=${projectId(PROJECT, home)}`, serve.url).href;

/** Opens the card's execution log and starts the run from the Run button under it. */
async function openLog(page: Page, title: string, greeting = true) {
  await page.goto(boardUrl());
  // On a phone the lanes are tabs.
  if ((page.viewportSize()?.width ?? 1280) < 600) await page.getByRole('tab', { name: /^Todo/ }).click();
  await page.getByRole('button', { name: new RegExp(title) }).first().click();
  await page.getByRole('button', { name: 'Execution log' }).click();
  const dialog = page.getByRole('dialog', { name: /Run log/ });
  await expect(dialog).toBeVisible();
  // The card never ran: the log is empty, and Run starts a new session.
  await expect(dialog.getByText('No run yet')).toBeVisible();
  await dialog.getByRole('button', { name: 'Run', exact: true }).click();
  await expect(field(dialog)).toBeVisible();
  // A long log follows its end, so the greeting is far above the rows that are drawn.
  if (greeting) await expect(dialog.getByText('Ready for instructions.')).toBeVisible();
  return dialog;
}

const field = (dialog: ReturnType<Page['locator']>) => dialog.getByRole('textbox', { name: 'Note to the run' });

for (const device of ['desktop', 'phone'] as const) {
  test.describe(device, () => {
    if (device === 'phone') test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

    test('a note sent to a live run shows as a bubble delivered live, and the agent answers it', async ({ page }) => {
      setMode('plain');
      const card = addCard(`Live note ${device}`);
      cli('mv', String(card), 'todo', '--actor', 'human');
      const dialog = await openLog(page, `Live note ${device}`);
      const box = field(dialog);
      if (device === 'desktop') {
        await box.fill('Please use the new API.');
        await box.press('Shift+Enter');
        await box.pressSequentially('Thanks.');
        await box.press('Enter');
      } else {
        // Enter adds a line on a phone; the button sends.
        await box.fill('Please use the new API.');
        await box.press('Enter');
        await box.pressSequentially('Thanks.');
        await expect(box).toHaveValue('Please use the new API.\nThanks.');
        await dialog.getByRole('button', { name: 'Send', exact: true }).click();
      }
      const bubble = dialog.locator('[data-note-key]').filter({ hasText: 'Please use the new API.' });
      await expect(bubble).toBeVisible();
      await expect(bubble.getByText(/Delivered live|Seen by the agent/)).toBeVisible();
      await expect(dialog.getByText('Got your note.')).toBeVisible();
      await expect(box).toHaveValue('');
      // The run ends after its turn; its session was saved, so the bottom is a Resume button.
      const resume = dialog.getByRole('button', { name: 'Resume', exact: true });
      await expect(resume).toBeVisible();
      await expect(field(dialog)).toHaveCount(0);
      await resume.click();
      // The run goes on in the same log: a separator opens run 2, and the message field is back.
      await expect(dialog.getByText('Resumed the session.')).toBeVisible();
      await expect(dialog.getByText(/Run 2 · resumed/)).toBeVisible();
      await expect(dialog.getByText(/Run 1 ·/)).toBeVisible();
    });

    test('a note for a card whose run has ended without a session waits as queued', async ({ page }) => {
      setMode('nosession');
      const card = addCard(`Queued note ${device}`);
      cli('mv', String(card), 'todo', '--actor', 'human');
      const dialog = await openLog(page, `Queued note ${device}`);
      writeFileSync(path.join(state, 'go'), '');
      await expect(dialog.getByText(/starts a new one/)).toBeVisible();
      await expect(field(dialog)).toHaveCount(0);
      await page.evaluate(
        async ({ id }) => {
          const token = document.querySelector<HTMLMetaElement>('meta[name="rap-token"]')?.content ?? '';
          const form = new FormData();
          form.append('text', 'Please look at this later.');
          form.append('targetTaskId', String(id));
          const project = new URLSearchParams(location.search).get('project');
          await fetch(`/api/projects/${project}/messages/requests`, { method: 'POST', headers: { 'X-Rap-Token': token }, body: form });
        },
        { id: card },
      );
      const bubble = dialog.locator('[data-note-key]').filter({ hasText: 'Please look at this later.' });
      await expect(bubble.getByText('Queued')).toBeVisible();
    });

    test('scrolled up, the jump button counts the new messages and not the tool calls', async ({ page }) => {
      setMode('many');
      const card = addCard(`Many steps ${device}`);
      cli('mv', String(card), 'todo', '--actor', 'human');
      const dialog = await openLog(page, `Many steps ${device}`, false);
      const log = dialog.getByRole('log');
      await expect(dialog.getByText('Step 24 done.')).toBeVisible();
      await log.evaluate((el) => {
        el.scrollTop = 0;
        el.dispatchEvent(new Event('scroll'));
      });
      await expect(dialog.getByRole('button', { name: /new message/ })).toHaveCount(0);
      writeFileSync(path.join(state, 'go'), '');
      const jump = dialog.getByRole('button', { name: '3 new messages' });
      await expect(jump).toBeVisible();
      await jump.click();
      await expect(dialog.getByText('Step c done.')).toBeVisible();
      await expect(dialog.getByRole('button', { name: /new message/ })).toHaveCount(0);
    });

    test('a picture is attached, sent with the note, and shown in its bubble', async ({ page }) => {
      setMode('plain');
      const card = addCard(`Picture ${device}`);
      cli('mv', String(card), 'todo', '--actor', 'human');
      const dialog = await openLog(page, `Picture ${device}`);
      // The picker shows a thumbnail, which can be removed again.
      await dialog.getByTestId('composer-picker').setInputFiles(path.join(home, 'shot.png'));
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
      await field(dialog).fill('This is the screen.');
      await dialog.getByRole('button', { name: 'Send', exact: true }).click();
      const bubble = dialog.locator('[data-note-key]').filter({ hasText: 'This is the screen.' });
      const thumb = bubble.getByRole('button', { name: /shot\.png/ });
      await expect(thumb).toBeVisible();
      // Once the note list is read again, the picture is the one the server stores.
      await expect(thumb.locator('img[src*="/attachments/"]')).toHaveJSProperty('complete', true);
      await expect(bubble.getByText(/Delivered live|Seen by the agent/)).toBeVisible();
    });
  });
}

test.describe('phone layout', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  test('with the keyboard closed the composer sits right above the bottom bar, with or without a home indicator', async ({
    page,
  }) => {
    setMode('plain');
    const card = addCard('Composer gap');
    cli('mv', String(card), 'todo', '--actor', 'human');
    const dialog = await openLog(page, 'Composer gap');
    await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
    const nav = page.locator('.phone-nav');
    const footer = dialog.locator('.surface__footer');
    const sheet = page.locator('.mobile-drawer[data-slot="drawer-popup"]');
    await expect(nav).toBeVisible();
    const sheetHeights: number[] = [];
    for (const safeBottom of ['0px', '34px']) {
      await page.evaluate((value) => document.documentElement.style.setProperty('--safe-bottom', value), safeBottom);
      await expect
        .poll(async () => {
          const [f, n] = await Promise.all([footer.boundingBox(), nav.boundingBox()]);
          return f && n ? Math.round(n.y - (f.y + f.height)) : null;
        }, { message: `gap between the composer and the bar with --safe-bottom ${safeBottom}` })
        .toBe(0);
      await expect(footer).toHaveCSS('padding-bottom', '10px');
      sheetHeights.push((await sheet.boundingBox())?.height ?? 0);
    }
    // The sheet keeps the card detail's height; the bar grows with the home indicator, and the
    // conversation takes what is left.
    expect(sheetHeights[1] - sheetHeights[0]).toBe(24);
  });
});
