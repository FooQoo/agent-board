import { describe, expect, it } from 'vitest';
import { DEFAULT_NOTIFICATION_SETTINGS, parseNotificationSettings } from './model';

describe('parseNotificationSettings', () => {
  it('accepts the shape the server sends, and the defaults', () => {
    expect(parseNotificationSettings(DEFAULT_NOTIFICATION_SETTINGS)).toEqual(
      DEFAULT_NOTIFICATION_SETTINGS,
    );
  });

  it('has the defaults results on, history off, summary on every hour', () => {
    const { kinds, summary } = DEFAULT_NOTIFICATION_SETTINGS;
    expect(kinds).toEqual({
      results: true,
      history: false,
      summary: true,
    });
    expect(summary).toEqual({ intervalMinutes: 60 });
  });

  it('rejects an interval the server does not offer', () => {
    const base = DEFAULT_NOTIFICATION_SETTINGS;
    expect(parseNotificationSettings({ ...base, summary: { intervalMinutes: 45 } })).toBeNull();
    expect(parseNotificationSettings({ ...base, summary: undefined })).toBeNull();
    expect(parseNotificationSettings({ ...base, summary: { intervalMinutes: 0 } })).toEqual({
      ...base,
      summary: { intervalMinutes: 0 },
    });
  });

  it('ignores a kind it does not know, such as the retired questions kind', () => {
    const base = DEFAULT_NOTIFICATION_SETTINGS;
    expect(
      parseNotificationSettings({ ...base, kinds: { ...base.kinds, questions: true } }),
    ).toEqual(base);
  });

  it('rejects a missing flag and a bad revision', () => {
    const base = DEFAULT_NOTIFICATION_SETTINGS;
    expect(parseNotificationSettings(null)).toBeNull();
    expect(parseNotificationSettings({ ...base, kinds: { results: true } })).toBeNull();
    expect(parseNotificationSettings({ ...base, revision: -1 })).toBeNull();
  });
});
