import { makeHome, removeHome, startServe, stopServe, type Serve } from './cli';
import { test as base } from './fixtures';

export * from './fixtures';

/** A serve of this one test, on a data area of its own, and the area it shows. */
export interface OwnServe {
  home: string;
  /** The serve's address, such as `http://127.0.0.1:53124/`. It does not change when the serve is restarted. */
  url: string;
  port: number;
  /** Stop the serve and start it again on the same port and the same data, so an open page reconnects to the same address. */
  restart: () => Promise<void>;
  /** Stop the serve and leave it stopped (the test starts it again with `restart`). */
  stop: () => Promise<void>;
}

/**
 * `test` for a spec that needs a data area and a serve of its own, such as an empty project catalog or a serve that
 * is stopped and started again under an open page. Every test gets a new area and a new serve (`ownServe`), and
 * the page opens on it (`baseURL`). The area is empty: the test builds the projects it needs with the CLI helpers
 * (which take its `home`), and the area is deleted with the test.
 */
export const test = base.extend<{ ownServe: OwnServe; guide: 'skipped' | 'unseen' }>({
  // The first-run guide of the area: skipped by default, so the board is seen without the guide on top. The guide's
  // own specs set `test.use({ guide: 'unseen' })`.
  guide: ['skipped', { option: true }],
  ownServe: async ({ fakeAgents, guide }, use, testInfo) => {
    const home = makeHome(`own-${testInfo.workerIndex}`, guide);
    let serve: Serve | undefined = await startServe(home, 0, { env: fakeAgents.env });
    const port = serve.port;
    const url = serve.url;
    await use({
      home,
      url,
      port,
      stop: async () => {
        await stopServe(serve);
        serve = undefined;
      },
      restart: async () => {
        await stopServe(serve);
        serve = await startServe(home, port, { env: fakeAgents.env });
      },
    });
    await stopServe(serve);
    removeHome(home);
  },
  baseURL: async ({ ownServe }, use) => {
    await use(ownServe.url);
  },
});
