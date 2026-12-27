import { spawnSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { phoneBar } from '../../helpers/board-ui';
import { cliBinary, cliEnv, mainHome } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { openHeaderItem, waitForSync } from '../../helpers/ui';

// The Lamp screen shows the agents' chats as the plugin's hook reports them. The hook command reads the agent's event
// on standard input and sends it to the worker's serve, as `agboard lamp hook --agent claude` does in a real session.
// Lamp is shared by the whole serve, so each test names its chat uniquely and ends it afterwards.

/** Runs the Lamp hook of Claude Code with `payload` on standard input, against the worker's serve. */
function lampHook(payload: Record<string, unknown>): void {
  const result = spawnSync(cliBinary(), ['lamp', 'hook', '--agent', 'claude'], {
    env: cliEnv(mainHome()),
    cwd: mainHome(),
    encoding: 'utf8',
    input: JSON.stringify(payload),
  });
  if (result.error) throw result.error;
  // The hook prints nothing and always exits 0, whatever happens.
  expect(result.status).toBe(0);
  expect(result.stdout).toBe('');
}

/** A chat of its own: its session and folder, and the events that start and end it. A chat with no title is named by its folder. */
function chat() {
  const id = randomUUID();
  const folder = `lamp-${id.slice(0, 8)}`;
  const base = { session_id: id, cwd: `/work/${folder}` };
  return {
    title: folder,
    working: () => lampHook({ ...base, hook_event_name: 'PreToolUse', tool_name: 'Bash', tool_input: { command: 'make test' } }),
    end: () => lampHook({ ...base, hook_event_name: 'SessionEnd' }),
  };
}

const lampScreen = (page: Page) => page.getByRole('region', { name: 'Lamp' });

test('the PC menu opens Lamp, and a chat the hook reports appears on it', async ({ page }) => {
  const session = chat();
  await page.goto('/');
  await waitForSync(page);
  await openHeaderItem(page, 'Lamp');
  const screen = lampScreen(page);
  await expect(screen).toBeVisible();

  session.working();
  const card = screen.locator('[data-state]').filter({ hasText: session.title });
  await expect(card).toBeVisible();
  await expect(card).toHaveAttribute('data-state', 'working');
  // The hook carries no command or prompt of the chat.
  await expect(screen).not.toContainText('make test');

  // A chat that ends leaves the board.
  session.end();
  await expect(card).toHaveCount(0);
});

test('the phone bar opens Lamp, and a chat the hook reports appears on it', async ({ page }) => {
  const session = chat();
  session.working();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/');
  await phoneBar(page).getByRole('button', { name: 'Lamp' }).click();
  const screen = lampScreen(page);
  await expect(screen).toBeVisible();
  await expect(screen.locator('[data-state]').filter({ hasText: session.title })).toBeVisible();
  session.end();
  await expect(screen.locator('[data-state]').filter({ hasText: session.title })).toHaveCount(0);
});
