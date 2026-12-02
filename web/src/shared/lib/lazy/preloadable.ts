import {
  Component,
  type ComponentType,
  createElement,
  lazy,
  type ReactNode,
  useState,
} from 'react';
import { LoadFailedNotice } from '../../ui/stale-page-notice/StalePageNotice';

/** The errors that came from fetching a part's code, so a boundary tells them from a render error. */
const loadErrors = new WeakSet<object>();

/**
 * Catches a failed fetch of the part's code and shows a notice with a retry button in its place; the
 * rest of the page stays as it is. A render error of the part is not its business: it goes on to
 * the boundary above.
 */
class LoadBoundary extends Component<
  { onRetry: () => void; children?: ReactNode },
  { failure: unknown }
> {
  state: { failure: unknown } = { failure: null };

  static getDerivedStateFromError(error: unknown) {
    return { failure: error };
  }

  render() {
    const { failure } = this.state;
    if (failure === null) return this.props.children;
    if (typeof failure !== 'object' || !loadErrors.has(failure)) throw failure;
    return createElement(LoadFailedNotice, { onRetry: this.props.onRetry });
  }
}

/**
 * A component whose code is split out of the first script. `preload` fetches it, and a page calls
 * it once its first screen is shown, so the code is usually there before the component is needed.
 * An instance created after the code arrived renders at once; one created before suspends until it
 * arrives, so the caller wraps it in `Suspense`. When the fetch fails (the server is stopped, the
 * network is gone), only the part shows a notice with a retry button, and the retry fetches again.
 */
export function preloadable<P extends object>(
  load: () => Promise<ComponentType<P>>,
): { Component: ComponentType<P>; preload: () => Promise<ComponentType<P>> } {
  let loaded: ComponentType<P> | null = null;
  let pending: Promise<ComponentType<P>> | null = null;
  const preload = () => {
    pending ??= load().then(
      (component) => {
        loaded = component;
        return component;
      },
      (error: unknown) => {
        // A failed fetch can be tried again by the next caller.
        pending = null;
        const failure = error instanceof Error ? error : new Error(String(error));
        loadErrors.add(failure);
        throw failure;
      },
    );
    return pending;
  };
  // React remembers a rejected `lazy` for good, so a retry makes a new one. Every instance shares the
  // current one: an instance that suspends before it is shown starts over on each attempt, and a
  // lazy of its own would fetch again each time while the fetch keeps failing.
  const makeLazy = () => lazy(async () => ({ default: await preload() }));
  let current = makeLazy();
  function Preloadable(props: P) {
    // The element type stays the same for the life of an instance, so it is never remounted.
    const [type, setType] = useState<ComponentType<P>>(() => loaded ?? current);
    const [attempt, setAttempt] = useState(0);
    return createElement(
      LoadBoundary,
      {
        key: attempt,
        onRetry: () => {
          current = makeLazy();
          setType(() => loaded ?? current);
          setAttempt((count) => count + 1);
        },
      },
      createElement(type, props),
    );
  }
  return { Component: Preloadable, preload };
}
