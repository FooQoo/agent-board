// The one instant the E2E suite and the capture scripts treat as "now", and how a browser is pinned to it. It is a
// plain module (not TypeScript) so the capture scripts, which run under plain Node, import the same code as the specs.

/**
 * The instant the browser clock is fixed to when a spec or a capture asks for it: a UTC time that is not near a day,
 * month, or year boundary. The suite's browser time zone is UTC (playwright.config.ts) and the CLI and the serve run
 * with TZ=UTC, so a time shown on screen is this instant's UTC time whatever the machine's own zone.
 */
export const fixedInstant = '2026-03-14T09:41:00Z';

/**
 * Fix every page of `target` (a page or a browser context) to `instant` (UTC): `Date.now()` and `new Date()` return it
 * and stay there, while timers keep running, so waits and animations behave as usual. Call it before the page loads,
 * or load the page again after it. This fixes the browser only: the serve and the CLI read the machine's clock
 * themselves (the capture scripts also give them the same instant through AGBOARD_FIXED_NOW).
 */
export async function pinClock(target, instant = fixedInstant) {
  await target.clock.setFixedTime(new Date(instant));
}
