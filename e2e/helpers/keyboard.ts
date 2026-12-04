import type { Page } from '@playwright/test';

type Keyboard = { setKeyboard: (height: number) => void };

/**
 * Stand in for the software keyboard of iOS Safari. Safari keeps the layout viewport at full height and only shrinks
 * the visual viewport when the keyboard opens, which Chromium does not do; this replaces `window.visualViewport` with
 * an object whose height `setKeyboard` shrinks. Call it before the page loads (it is an init script).
 */
export async function installKeyboardStandIn(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const target = new EventTarget();
    const state = { shrink: 0 };
    const root = () => document.documentElement;
    const fake = Object.defineProperties(target, {
      height: { get: () => root().clientHeight - state.shrink },
      width: { get: () => root().clientWidth },
      offsetTop: { value: 0 },
      offsetLeft: { value: 0 },
      pageLeft: { value: 0 },
      pageTop: { get: () => window.scrollY },
      scale: { value: 1 },
    });
    Object.defineProperty(window, 'visualViewport', { value: fake, configurable: true });
    (window as unknown as Keyboard).setKeyboard = (height) => {
      state.shrink = height;
      target.dispatchEvent(new Event('resize'));
    };
  });
}

/** Open the stand-in keyboard at `height` px (0 closes it). The page opens it for a focused text field only. */
export function setKeyboard(page: Page, height: number): Promise<void> {
  return page.evaluate((value) => (window as unknown as Keyboard).setKeyboard(value), height);
}
