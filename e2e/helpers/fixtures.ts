import { mkdtempSync, rmSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test as base, type BrowserContext, type Page } from '@playwright/test';
import { installFakeAgents, type FakeAgents } from './agents/install.mjs';
import { resetPreferences } from './preferences';
import { cliBinary, mainProject, makeHome, removeHome, resetBoard, serveStartTimeout, startServe, stopServe, type Serve } from './cli';

// Every spec imports `test` and `expect` from here instead of from @playwright/test.
export * from '@playwright/test';

/**
 * The instant the browser clock is fixed to when a spec asks for it: a UTC time that is not near a day, month,
 * or year boundary. The suite's browser time zone is UTC (playwright.config.ts) and the CLI and the serve run with
 * TZ=UTC, so a time shown on screen is this instant's UTC time whatever the machine's own zone.
 */
export const fixedInstant = '2026-03-14T09:41:00Z';

/**
 * Fix the browser's clock to `instant` (UTC): `Date.now()` and `new Date()` in the page return it and stay there,
 * while timers keep running, so waits and animations behave as usual. Call it before the page loads, or load the
 * page again after it. This fixes the browser only: the serve and the CLI read the machine's clock themselves.
 */
export async function pinClock(target: Page | BrowserContext, instant: string | Date = fixedInstant): Promise<void> {
  await target.clock.setFixedTime(new Date(instant));
}

interface TestOptions {
  /**
   * Fix every page of the test to this UTC instant (see `pinClock`), for a spec whose result depends on the time
   * the browser shows. `test.use({ fixedTime: fixedInstant })`. Null leaves the browser on the real clock.
   */
  fixedTime: string | null;

  /**
   * The fixture agents have no tool, so a request with no card could not start its planning session
   * (the server answers 409). By default the browser drops the `plan` part of such a request, so the
   * request is saved as it was before; a spec of the planning start itself sets this to false.
   */
  dropPlanPart: boolean;
}

interface TestFixtures {
  /**
   * The fake agent CLIs on this worker's main serve (see docs/dev/concepts/fake-agents.md). Every test starts with
   * the default script, no signals or marks, and empty launch logs.
   */
  fakeAgents: FakeAgents;
  /** Every test starts with the saved language and theme at their defaults, so no value leaks from the test before. */
  savedSettings: void;
}

interface WorkerFixtures {
  /** This worker's data area and the main serve on it; the serve finds the fake agent CLIs first on its PATH. */
  mainServe: Serve & { home: string; fake: FakeAgents };
}

/**
 * Each worker gets its own data area with the board fixture in the `agent-board` project, and its own
 * `agboard serve` on a port the system picks. The worker records both in its environment, where `mainHome()`,
 * `mainUrl()` and the CLI helpers read them, and every page opens on that serve through `baseURL`. Specs in
 * one worker run one after another, so they share the area as they did when the suite had one worker.
 */
export const test = base.extend<TestOptions & TestFixtures, WorkerFixtures>({
  fixedTime: [null, { option: true }],
  dropPlanPart: [true, { option: true }],
  context: async ({ context, dropPlanPart, fixedTime }, use) => {
    if (fixedTime) await pinClock(context, fixedTime);
    if (dropPlanPart) {
      await context.route('**/api/projects/*/messages/requests', async (route) => {
        const body = route.request().postDataBuffer();
        if (route.request().method() !== 'POST' || !body) return route.continue();
        const text = body.toString('latin1').replace(/--[^\r\n]+\r\nContent-Disposition: form-data; name="plan"\r\n\r\ntrue\r\n/, '');
        return route.continue({ postData: Buffer.from(text, 'latin1') });
      });
    }
    await use(context);
  },
  savedSettings: [
    async ({ mainServe }, use) => {
      await resetPreferences(mainServe.url.replace(/\/$/, ''));
      await use();
    },
    { auto: true },
  ],
  fakeAgents: [
    async ({ mainServe }, use) => {
      mainServe.fake.reset();
      await use(mainServe.fake);
    },
    { auto: true },
  ],
  mainServe: [
    async ({}, use, workerInfo) => {
      const home = makeHome(`main-${workerInfo.workerIndex}`);
      process.env.AGBOARD_E2E_HOME = home;
      resetBoard(mainProject, home);
      // The fake CLIs sit on a folder of their own, first on the PATH of this worker's serve only.
      const fakeDir = mkdtempSync(path.join(os.tmpdir(), `agent-board-e2e-fake-${workerInfo.workerIndex}-`));
      const fake = installFakeAgents(fakeDir, { binary: cliBinary() });
      const serve = await startServe(home, 0, { env: fake.env });
      process.env.AGBOARD_E2E_MAIN_URL = serve.url;
      await use({ ...serve, home, fake });
      await stopServe(serve);
      delete process.env.AGBOARD_E2E_MAIN_URL;
      delete process.env.AGBOARD_E2E_HOME;
      removeHome(home);
      rmSync(fakeDir, { recursive: true, force: true });
    },
    { scope: 'worker', auto: true, timeout: serveStartTimeout + 30_000 },
  ],
  baseURL: async ({ mainServe }, use) => {
    await use(mainServe.url);
  },
});
