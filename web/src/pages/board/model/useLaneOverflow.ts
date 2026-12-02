import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';

/**
 * How the four lanes share the board's width (see `.board__lanes[data-fit]` in app.css):
 * - `all`: lanes of at least 200px fit side by side; the width rules of app.css apply as they are.
 * - `squeeze`: they do not, but lanes of at least 160px do (a portrait tablet with no card open); the
 *   four lanes share the width and nothing scrolls.
 * - `pair`: not even that (a card is open beside the lanes); two lanes share the width and the area
 *   scrolls sideways one lane at a time, so no lane is left cut in half.
 */
export type LaneFit = 'all' | 'squeeze' | 'pair';

const LANES = 4;
const FULL_LANE = 200;
const NARROW_LANE = 160;

/** Which sides of the lanes area have lanes scrolled out of view, and where the area sits in the board. */
export interface LaneOverflow {
  before: boolean;
  after: boolean;
  top: number;
  height: number;
}

const NONE: LaneOverflow = { before: false, after: false, top: 0, height: 0 };

function same(a: LaneOverflow, b: LaneOverflow): boolean {
  return a.before === b.before && a.after === b.after && a.top === b.top && a.height === b.height;
}

/** The fit for an area `width` wide (padding included) with the given padding and gap. */
export function laneFit(width: number, padding: number, gap: number): LaneFit {
  const room = (lane: number) => LANES * lane + (LANES - 1) * gap + padding;
  if (width >= room(FULL_LANE)) return 'all';
  if (width >= room(NARROW_LANE)) return 'squeeze';
  return 'pair';
}

/**
 * The side padding of the lanes area in app.css (24px each side). The pair layout narrows it, so it is
 * not read back from the page: a fit measured with its own padding would flip back and forth.
 */
const AREA_PADDING = 48;

function fitOf(lanes: HTMLElement): LaneFit {
  const gap = Number.parseFloat(getComputedStyle(lanes).columnGap) || 0;
  return laneFit(lanes.clientWidth, AREA_PADDING, gap);
}

function prefersReducedMotion(): boolean {
  return typeof window.matchMedia === 'function'
    ? window.matchMedia('(prefers-reduced-motion: reduce)').matches
    : false;
}

/**
 * Brings the lane of the open card into view when the lanes scroll sideways. Only the horizontal
 * position moves: the page and the lane's own list stay where they are.
 */
function revealSelectedLane(lanes: HTMLElement): void {
  if (lanes.scrollWidth - lanes.clientWidth <= 1) return;
  const lane = lanes.querySelector('.card[aria-current="true"]')?.closest('.lane');
  if (!(lane instanceof HTMLElement)) return;
  const inset = Number.parseFloat(getComputedStyle(lanes).scrollPaddingLeft) || 0;
  const area = lanes.getBoundingClientRect();
  const box = lane.getBoundingClientRect();
  if (box.left < area.left + inset) lanes.scrollLeft -= area.left + inset - box.left;
  else if (box.right > area.right - inset) lanes.scrollLeft += box.right - (area.right - inset);
}

/**
 * Watches the lanes area of the board: chooses how the lanes share its width, tells which side has
 * lanes out of view so the board can show a cue there, and moves the lanes by one when the cue is
 * pressed. When a card opens, or the area changes width because the detail panel opened beside it,
 * the open card's lane is brought into view.
 */
export function useLaneOverflow(selectedId: number | null) {
  const [lanes, setLanes] = useState<HTMLElement | null>(null);
  const [fit, setFit] = useState<LaneFit>('all');
  const [overflow, setOverflow] = useState<LaneOverflow>(NONE);
  // The last horizontal position, for a lanes area that is drawn anew (a card changing lane remounts it).
  const position = useRef(0);
  // The side of the cue last pressed, to keep the keyboard focus when that cue goes away.
  const stepped = useRef<'before' | 'after' | null>(null);

  const measure = useCallback(() => {
    if (!lanes) return;
    position.current = lanes.scrollLeft;
    setFit(fitOf(lanes));
    const room = lanes.scrollWidth - lanes.clientWidth;
    const next: LaneOverflow =
      room > 1
        ? {
            before: lanes.scrollLeft > 1,
            after: room - lanes.scrollLeft > 1,
            top: lanes.offsetTop,
            height: lanes.offsetHeight,
          }
        : NONE;
    setOverflow((current) => (same(current, next) ? current : next));
  }, [lanes]);

  // A new lanes area starts where the last one was, not back at the Backlog.
  useLayoutEffect(() => {
    if (lanes) lanes.scrollLeft = position.current;
  }, [lanes]);

  // A new fit changes the lanes' widths: bring the open card's lane back and measure the new overflow.
  // biome-ignore lint/correctness/useExhaustiveDependencies: fit and selectedId trigger the reveal
  useLayoutEffect(() => {
    if (!lanes) return;
    if (selectedId !== null) revealSelectedLane(lanes);
    measure();
  }, [lanes, fit, selectedId, measure]);

  useEffect(() => {
    if (!lanes) return;
    let width = lanes.clientWidth;
    lanes.addEventListener('scroll', measure, { passive: true });
    const observer =
      typeof ResizeObserver === 'undefined'
        ? null
        : new ResizeObserver(() => {
            // The detail panel opening or closing changes the width: keep the open card's lane in view.
            if (lanes.clientWidth !== width) {
              width = lanes.clientWidth;
              revealSelectedLane(lanes);
            }
            measure();
          });
    observer?.observe(lanes);
    return () => {
      lanes.removeEventListener('scroll', measure);
      observer?.disconnect();
    };
  }, [lanes, measure]);

  // The pressed cue goes away at the end of the lanes: give its focus to the cue on the other side.
  useEffect(() => {
    const side = stepped.current;
    if (!lanes || side === null || overflow[side]) return;
    stepped.current = null;
    const focus = document.activeElement;
    if (focus !== null && focus !== document.body) return;
    const other = side === 'before' ? 'after' : 'before';
    lanes
      .closest('.board')
      ?.querySelector<HTMLElement>(`.board__lanes-cue[data-side="${other}"] button`)
      ?.focus();
  }, [lanes, overflow]);

  /** Moves the lanes by one lane toward `side`; the snap points stop them at a lane's edge. */
  const step = useCallback(
    (side: 'before' | 'after') => {
      if (!lanes) return;
      stepped.current = side;
      const lane = lanes.querySelector('.lane');
      const gap = Number.parseFloat(getComputedStyle(lanes).columnGap) || 0;
      const distance = (lane?.getBoundingClientRect().width ?? lanes.clientWidth / 2) + gap;
      lanes.scrollBy({
        left: side === 'after' ? distance : -distance,
        behavior: prefersReducedMotion() ? 'auto' : 'smooth',
      });
    },
    [lanes],
  );

  return { ref: setLanes, fit, overflow, step };
}
