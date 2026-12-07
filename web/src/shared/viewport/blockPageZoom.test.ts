import { describe, expect, it } from 'vitest';
import { blockPageZoom } from './blockPageZoom';

describe('blockPageZoom', () => {
  it('cancels the page pinch of iOS Safari until it is stopped', () => {
    const target = new EventTarget() as unknown as Document;
    const stop = blockPageZoom(target);
    const pinch = new Event('gesturestart', { cancelable: true });
    target.dispatchEvent(pinch);
    expect(pinch.defaultPrevented).toBe(true);

    stop();
    const later = new Event('gesturestart', { cancelable: true });
    target.dispatchEvent(later);
    expect(later.defaultPrevented).toBe(false);
  });
});
