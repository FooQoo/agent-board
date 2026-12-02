import './support/web-streams';
import { EventSource } from 'eventsource';
import { afterAll, afterEach, beforeAll, beforeEach, vi } from 'vitest';
import {
  assertNoUnhandledProductRequests,
  failOnUnhandledProductRequest,
  mswServer,
} from './support/msw';

// Node and jsdom have no `EventSource`; this one reads the stream with `fetch`, which MSW answers.
if (typeof globalThis.EventSource === 'undefined')
  globalThis.EventSource = EventSource as unknown as typeof globalThis.EventSource;

// The date format leaves the year out only for the current one, and the fixtures are dated in 2026: the clock
// starts inside that year (and keeps running), so a test does not depend on the year the suite runs in.
beforeEach(() => {
  if (!vi.isFakeTimers()) {
    vi.useFakeTimers({
      toFake: ['Date'],
      now: new Date('2026-12-02T12:00:00Z'),
      shouldAdvanceTime: true,
    });
  }
});

// Product requests are answered by MSW handlers that a test adds with `useMockServer`; one that no
// handler answers fails, so a test never reaches a real server by accident.
beforeAll(() => mswServer.listen({ onUnhandledFrame: failOnUnhandledProductRequest }));
afterEach(() => {
  mswServer.resetHandlers();
  assertNoUnhandledProductRequests();
});
afterAll(() => mswServer.close());

// Files marked `// @vitest-environment node` have no DOM: they get none of the browser stubs
// below, nor Testing Library's cleanup or the page code preloaded for dialogs.
if (typeof window !== 'undefined') {
  const { cleanup } = await import('@testing-library/react');

  if (typeof window.matchMedia === 'undefined') {
    window.matchMedia = (media) => ({
      media,
      matches: false,
      onchange: null,
      addListener() {},
      removeListener() {},
      addEventListener() {},
      removeEventListener() {},
      dispatchEvent: () => false,
    });
  }

  if (typeof globalThis.ResizeObserver === 'undefined') {
    globalThis.ResizeObserver = class ResizeObserver {
      observe() {}
      unobserve() {}
      disconnect() {}
    };
  }

  // jsdom has no layout: every observed element counts as visible, once, after it is observed.
  if (typeof globalThis.IntersectionObserver === 'undefined') {
    globalThis.IntersectionObserver = class StubIntersectionObserver {
      private readonly callback: IntersectionObserverCallback;
      constructor(callback: IntersectionObserverCallback) {
        this.callback = callback;
      }
      observe(target: Element) {
        const entry = { target, isIntersecting: true, intersectionRatio: 1 };
        setTimeout(() => {
          this.callback(
            [entry as unknown as IntersectionObserverEntry],
            this as unknown as IntersectionObserver,
          );
        }, 0);
      }
      unobserve() {}
      disconnect() {}
      takeRecords() {
        return [];
      }
    } as unknown as typeof globalThis.IntersectionObserver;
  }

  // jsdom has no layout, but CodeMirror measures text through Range rectangles.
  const emptyRects = () => ({
    length: 0,
    item: () => null,
    [Symbol.iterator]: [][Symbol.iterator],
  });
  if (typeof Range.prototype.getClientRects !== 'function') {
    Range.prototype.getClientRects = emptyRects as unknown as Range['getClientRects'];
  }
  if (typeof Range.prototype.getBoundingClientRect !== 'function') {
    Range.prototype.getBoundingClientRect = () => new DOMRect(0, 0, 0, 0);
  }

  afterEach(() => {
    cleanup();
  });

  // Code that the pages load after their first screen is fetched before each file's tests, so a
  // dialog opens in the same render as it would once the page has settled.
  beforeAll(async () => {
    const [
      { actionDialog },
      { settingsDialog },
      { preloadMonitorDrawer },
      { boardWorkspace },
      { guideLayer },
    ] = await Promise.all([
      import('../src/app/dialogs/lazyDialogs'),
      import('../src/features/settings/ui/settingsSlot'),
      import('../src/pages/monitor/View'),
      import('../src/app/App'),
      import('../src/app/onboarding/lazyGuide'),
    ]);
    await Promise.all([
      boardWorkspace.preload(),
      // The guide reads `/api/onboarding` when it mounts. Loaded late, it would mount after a
      // short test had ended and its request would reach no stub.
      guideLayer.preload(),
      actionDialog.preload(),
      settingsDialog.preload(),
      preloadMonitorDrawer(),
    ]);
  });
}
