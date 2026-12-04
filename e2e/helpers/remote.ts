import { mainProject, makeHome, projectId, removeHome, resetBoard } from './cli';
import { test as base } from './fixtures';
import { startPhoneEntrance, type PhoneEntrance } from './phone-entrance.mjs';

export * from './fixtures';

/**
 * The phone entrance of one test: the dedicated loopback backend behind an Edge stand-in that names the public Host
 * (helpers/phone-entrance.mjs). It runs over a data area of its own that holds the sample board of the suite in the
 * project `agent-board` (the same cards as the main serve's reset seed: #12 waits on a question, #13 is idle in
 * Doing, #14 to #16 are in Todo). The test seeds more into `home` with the CLI helpers first, then starts the
 * entrance with `start`; the entrance and the area are removed with the test.
 */
export interface Remote {
  home: string;
  /** The ID of the sample board's project, as the address names it. */
  project: string;
  /** Start the entrance. `warning` puts ngrok's free-plan warning page in front of it; `plainCookies` drops `Secure` from the session cookie, for WebKit, which refuses it over http. */
  start(options?: { warning?: boolean; plainCookies?: boolean }): Promise<PhoneEntrance>;
  /** What the phone opens: the board of the sample project, at the entrance. */
  phoneUrl(entrance: PhoneEntrance, query?: string): string;
}

export const test = base.extend<{ remote: Remote }>({
  remote: [
    async ({}, use, testInfo) => {
      const home = makeHome(`remote-${testInfo.workerIndex}`);
      resetBoard(mainProject, home);
      const project = projectId(mainProject, home);
      let started: PhoneEntrance | undefined;
      await use({
        home,
        project,
        async start(options = {}) {
          started = await startPhoneEntrance(home, options);
          return started;
        },
        phoneUrl: (entrance, query = '') => `${entrance.phoneOrigin}/?project=${project}${query}`,
      });
      await started?.stop();
      removeHome(home);
    },
    // Building the data area and starting the backend are slower than the test itself.
    { timeout: 120_000 },
  ],
});
