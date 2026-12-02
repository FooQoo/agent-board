import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Suspense } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { selectLocale } from '../../i18n';
import { preloadable } from './preloadable';

beforeEach(() => selectLocale('en'));
afterEach(cleanup);

const Part = () => <p>The part</p>;

function page(Component: ReturnType<typeof preloadable>['Component']) {
  return render(
    <main>
      <p>The rest of the page</p>
      <Suspense fallback={<p>Loading</p>}>
        <Component />
      </Suspense>
    </main>,
  );
}

describe('preloadable', () => {
  it('shows the part once its code has arrived', async () => {
    const { Component } = preloadable(async () => Part);
    page(Component);
    expect(await screen.findByText('The part')).toBeTruthy();
  });

  it('contains a failed fetch to a notice with a retry, and the retry fetches again', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    const load = vi
      .fn<() => Promise<typeof Part>>()
      .mockRejectedValueOnce(new Error('Failed to fetch dynamically imported module'))
      .mockResolvedValue(Part);
    const { Component } = preloadable(load);
    page(Component);

    // The page is not blank: the rest of it stays, and the failed part says so.
    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toContain('Part of this page could not be loaded');
    expect(screen.getByText('The rest of the page')).toBeTruthy();
    expect(screen.queryByText('The part')).toBeNull();

    await userEvent.click(screen.getByRole('button', { name: 'Retry' }));
    expect(await screen.findByText('The part')).toBeTruthy();
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
    expect(load).toHaveBeenCalledTimes(2);
  });

  it('does not fetch again and again while the fetch keeps failing', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    const load = vi.fn<() => Promise<typeof Part>>().mockRejectedValue(new Error('offline'));
    const { Component } = preloadable(load);
    page(Component);
    await screen.findByRole('alert');
    await new Promise((resolve) => setTimeout(resolve, 100));
    expect(load.mock.calls.length).toBeLessThanOrEqual(2);
  });

  it('leaves a render error of the part to the boundary above', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    const Broken = () => {
      throw new Error('boom');
    };
    const { Component } = preloadable(async () => Broken);
    const { container } = page(Component);
    // Nothing above catches it here, so the tree unmounts as it did before: the notice is not shown.
    await waitFor(() => expect(container.textContent).not.toContain('Part of this page'));
    expect(screen.queryByRole('alert')).toBeNull();
  });
});
