import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { STALE_PAGE_EVENT } from '../../src/app/api';
import { failureOf } from '../../src/shared/api/http';
import { StalePageNotice } from '../../src/shared/ui/stale-page-notice/StalePageNotice';
import { selectLocale } from '../../src/shared/i18n';

beforeEach(() => selectLocale('en'));
afterEach(() => vi.restoreAllMocks());

describe('StalePageNotice', () => {
  it('says the page is out of date and that typed text is lost on reload', () => {
    render(<StalePageNotice />);
    const alert = screen.getByRole('alert');
    expect(alert.textContent).toContain('This page is out of date');
    expect(alert.textContent).toContain('anything typed here is lost when you reload');
  });

  it('reloads the page from its button', () => {
    const reload = vi.fn();
    vi.stubGlobal('location', { ...window.location, reload });
    render(<StalePageNotice />);
    fireEvent.click(screen.getByRole('button', { name: 'Reload page' }));
    expect(reload).toHaveBeenCalledTimes(1);
    vi.unstubAllGlobals();
  });
});

describe('failureOf', () => {
  it('fires the stale-page event only for a page with an out-of-date token', async () => {
    const onStale = vi.fn();
    window.addEventListener(STALE_PAGE_EVENT, onStale);
    const other = await failureOf(
      Response.json(
        { error: { code: 'file_invalid', message: 'task.md', reason: 'Bad file.' } },
        { status: 422 },
      ),
    );
    expect(other.code).toBe('file_invalid');
    expect(onStale).not.toHaveBeenCalled();
    const stale = await failureOf(
      Response.json(
        { error: { code: 'page_out_of_date', message: 'Reload.', reason: 'Reload.' } },
        { status: 403 },
      ),
    );
    expect(stale.status).toBe(403);
    expect(onStale).toHaveBeenCalledTimes(1);
    window.removeEventListener(STALE_PAGE_EVENT, onStale);
  });
});
