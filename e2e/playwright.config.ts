import { createHash } from 'node:crypto';
import os from 'node:os';
import path from 'node:path';
import { defineConfig, devices } from '@playwright/test';
import { repoRoot } from './helpers/cli';

// Every `agboard` the suite runs inherits this environment. A command that would start a server in the background
// (a wait, the hook) must not do so: the specs start the servers they need, and an automatic one would try port 7420.
process.env.AGBOARD_AUTOSTART = '0';
// No command opens a real browser window during the suite.
process.env.AGBOARD_OPEN_BROWSER = '0';

// Each worker starts its own `agboard serve` on a port the system picks, with its own data area (see
// helpers/fixtures.ts), so workers and separate checkouts never share a port or a board. Tests run in parallel
// across workers and shards, one test at a time. Most specs reset the board before each test; a spec whose tests
// build on one another is kept in order with `test.describe.configure({ mode: 'default' })` or `serial`.
const workers = Number(process.env.AGBOARD_E2E_WORKERS) || Math.max(1, Math.floor(os.cpus().length / 2));

// Traces, screenshots, and failure context go to the OS temp directory, not into the repository. Playwright empties
// this folder at the start of a run, so each checkout has its own. The HTML report goes next to it, in a folder of
// its own, because the report folder must not sit inside the results folder that Playwright empties.
const checkout = createHash('sha256').update(repoRoot).digest('hex').slice(0, 8);
const outputDir = path.join(os.tmpdir(), `agent-board-e2e-results-${checkout}`);
const reportDir = path.join(os.tmpdir(), `agent-board-e2e-report-${checkout}`);

// The one spec that runs in WebKit and nowhere else.
const phoneEntranceSmoke = /smoke\/phone-entrance\.spec\.ts$/;

export default defineConfig({
  testDir: './tests',
  workers,
  fullyParallel: true,
  retries: 0,
  timeout: 60_000,
  expect: { timeout: 10_000 },
  outputDir,
  // On CI the `github` reporter writes each failure as an annotation (spec, step, and the condition it waited for)
  // and the HTML report is uploaded with the traces. Locally the list is enough.
  reporter: process.env.CI ? [['github'], ['list'], ['html', { open: 'never', outputFolder: reportDir }]] : [['list']],
  globalSetup: './global-setup.ts',
  use: {
    // baseURL comes from the worker's serve, in helpers/fixtures.ts.
    timezoneId: 'UTC',
    locale: 'en-US',
    viewport: { width: 1280, height: 900 },
    trace: 'retain-on-failure',
  },
  projects: [
    // The phone entrance smoke runs only in WebKit (below), so Chromium skips it: the same steps are covered one by
    // one in Chromium by tests/remote/ and tests/phone/, and running the smoke there too would add a second, redundant
    // pass of the slowest spec.
    { name: 'chromium', testIgnore: phoneEntranceSmoke, use: { browserName: 'chromium' } },
    // The WebKit engine (Safari's) runs only the phone entrance smoke: the first visit through ngrok's warning page,
    // the passcode, an answer, and a result's deep link, where Safari handles the cookie and the board's scripts and
    // stylesheets differently from Chromium. Every other phone spec runs in Chromium with a phone viewport, so it does
    // not need a second engine.
    { name: 'webkit-iphone', testMatch: phoneEntranceSmoke, use: { ...devices['iPhone 13'] } },
  ],
});
