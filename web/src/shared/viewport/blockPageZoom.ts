/**
 * Keep iOS Safari from zooming the page with a pinch. Safari ignores `user-scalable=no` in the
 * viewport meta and can still zoom the page past `touch-action`, but it lets a page cancel its own
 * `gesturestart`. Only the page's zoom is cancelled: the touches and pointers of the pinch still
 * arrive, so the lightbox keeps zooming its picture (see `useImageZoom`). Other browsers never send
 * the event. Returns a function that removes the listener.
 */
export function blockPageZoom(
  target: Pick<Document, 'addEventListener' | 'removeEventListener'> = document,
): () => void {
  const cancel = (event: Event) => event.preventDefault();
  target.addEventListener('gesturestart', cancel, { passive: false });
  return () => target.removeEventListener('gesturestart', cancel);
}
