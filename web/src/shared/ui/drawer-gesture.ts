import type { SyntheticEvent } from 'react';

const stop = (event: SyntheticEvent) => event.stopPropagation();

/**
 * Spread on an area inside a sheet that has a sideways swipe of its own (tabs that a finger turns,
 * rows that slide). Its presses and touches stay inside it: they do not pull the sheet, and they do
 * not reach the board under the sheet, whose React tree the sheet's portal still bubbles into.
 */
export const ownSwipeArea = {
  'data-base-ui-swipe-ignore': '',
  onPointerDown: stop,
  onPointerMove: stop,
  onPointerUp: stop,
  onPointerCancel: stop,
  onTouchStart: stop,
  onTouchMove: stop,
  onTouchEnd: stop,
  onTouchCancel: stop,
} as const;

/** Spread on a control in a sheet's draggable top area, so a press on it is a tap, not a pull. */
export const noDrawerPull = { onPointerDown: stop } as const;
