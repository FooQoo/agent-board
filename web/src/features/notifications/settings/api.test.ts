import { afterEach, describe, expect, it, vi } from 'vitest';
import { loadNotificationSettings, saveNotificationSettings } from './api';
import { DEFAULT_NOTIFICATION_SETTINGS } from './model';

const reply = (body: unknown, status = 200) => {
  const fetcher = vi.fn().mockResolvedValue(new Response(JSON.stringify(body), { status }));
  vi.stubGlobal('fetch', fetcher);
  return fetcher;
};

afterEach(() => vi.unstubAllGlobals());

describe('notification settings api', () => {
  it('reads the saved value', async () => {
    const fetcher = reply(DEFAULT_NOTIFICATION_SETTINGS);
    await expect(loadNotificationSettings()).resolves.toEqual(DEFAULT_NOTIFICATION_SETTINGS);
    expect(fetcher.mock.calls[0]?.[0]).toBe('/api/notification-settings');
  });

  it('sends a PUT with the patch as JSON', async () => {
    const fetcher = reply(DEFAULT_NOTIFICATION_SETTINGS);
    const kinds = { ...DEFAULT_NOTIFICATION_SETTINGS.kinds, history: true };
    await saveNotificationSettings({ kinds });
    const init = fetcher.mock.calls[0]?.[1] as RequestInit;
    expect(init.method).toBe('PUT');
    expect(JSON.parse(String(init.body))).toEqual({ kinds });
  });

  it('fails on a refusal, a body of another shape, and no answer', async () => {
    reply({}, 422);
    await expect(loadNotificationSettings()).rejects.toMatchObject({ status: 422 });
    reply({ kinds: 1 });
    await expect(loadNotificationSettings()).rejects.toMatchObject({ code: 'unexpected_response' });
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('offline')));
    await expect(loadNotificationSettings()).rejects.toMatchObject({ status: 0 });
  });
});
