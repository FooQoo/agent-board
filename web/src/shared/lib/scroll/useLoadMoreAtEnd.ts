import { observeElementRect } from '@tanstack/react-virtual';
import type { Rect, Virtualizer } from '@tanstack/react-virtual';
import { type RefObject, useEffect } from 'react';

/** What a paged list gives the hooks below: whether more pages exist, and how to ask for one. */
export interface LoadMorePages {
  hasMore: boolean;
  loadingMore: boolean;
  loadMoreFailed: boolean;
  loadMore: () => void;
}

/** What a scroller that reports no height (jsdom, a hidden box) is taken to be, so rows still draw. */
export const FALLBACK_HEIGHT = 800;

/** `observeElementRect` for a virtualizer, with a height for a scroller that reports none. */
export function observeRectWithFallback(
  instance: Virtualizer<HTMLElement, Element>,
  cb: (rect: Rect) => void,
) {
  return observeElementRect(instance, (rect) =>
    cb(rect.height > 0 ? rect : { ...rect, height: FALLBACK_HEIGHT }),
  );
}

/**
 * Asks for the next page when the last row is inside the virtualizer's rendered range (its
 * overscan included). A failed request waits for `retryMore` instead of asking again by itself.
 */
export function useLoadMoreAtEnd(
  lastRenderedIndex: number | undefined,
  rowCount: number,
  pages: LoadMorePages,
): void {
  const { hasMore, loadingMore, loadMoreFailed, loadMore } = pages;
  useEffect(() => {
    if (lastRenderedIndex === undefined || rowCount === 0) return;
    if (lastRenderedIndex < rowCount - 1) return;
    if (hasMore && !loadingMore && !loadMoreFailed) loadMore();
  }, [lastRenderedIndex, rowCount, hasMore, loadingMore, loadMoreFailed, loadMore]);
}

/** How far below the visible area the end of a plain list may be when its next page is asked for. */
const SIGHT_MARGIN = '0px 0px 200px 0px';

/**
 * For a list that is not virtualized: asks for the next page when the element at its end comes
 * near the visible area, inside whichever box scrolls it. The observer is made again after each
 * page, so a page too short to fill the box is followed by the next one. Nothing is asked while
 * `active` is false (a tab that is not shown), and a failed request waits for a retry.
 */
export function useLoadMoreOnSight(
  endRef: RefObject<Element | null>,
  active: boolean,
  rowCount: number,
  pages: LoadMorePages,
): void {
  const { hasMore, loadingMore, loadMoreFailed, loadMore } = pages;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new row count observes the end again, as the end may have moved out of or into sight.
  useEffect(() => {
    const end = endRef.current;
    if (!active || !end || !hasMore || loadingMore || loadMoreFailed) return;
    if (typeof IntersectionObserver === 'undefined') return;
    let live = true;
    const observer = new IntersectionObserver(
      (entries) => {
        if (!live || !entries.some((entry) => entry.isIntersecting)) return;
        live = false;
        observer.disconnect();
        loadMore();
      },
      // The margin reaches below only the box the observer watches, so it watches the scroller.
      { root: scrollerOf(end), rootMargin: SIGHT_MARGIN },
    );
    observer.observe(end);
    return () => {
      live = false;
      observer.disconnect();
    };
  }, [endRef, active, rowCount, hasMore, loadingMore, loadMoreFailed, loadMore]);
}

/** The nearest box above `element` that scrolls vertically, or `null` for the page itself. */
function scrollerOf(element: Element): Element | null {
  for (let box = element.parentElement; box; box = box.parentElement) {
    const { overflowY } = getComputedStyle(box);
    if (overflowY === 'auto' || overflowY === 'scroll') return box;
  }
  return null;
}
