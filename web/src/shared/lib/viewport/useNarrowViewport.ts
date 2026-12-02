import { useMediaQuery } from './useMediaQuery';

/** Below this width the board shows the phone layout. At and above it, the PC board. */
export const NARROW_VIEWPORT_QUERY = '(max-width: 767px)';

/** Below this width (a tablet, a narrow window) four lanes and a detail panel do not fit side by side. */
export const COMPACT_VIEWPORT_QUERY = '(max-width: 1099px)';

/** Whether the window is narrower than 768px. It follows a resize while the page is open. */
export function useNarrowViewport(): boolean {
  return useMediaQuery(NARROW_VIEWPORT_QUERY);
}

/** Whether the window is narrower than 1100px: a tablet or a narrow PC window. */
export function useCompactViewport(): boolean {
  return useMediaQuery(COMPACT_VIEWPORT_QUERY);
}
