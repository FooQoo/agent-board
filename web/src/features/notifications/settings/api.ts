import { HttpError, request } from '../../../shared/api/http';
import {
  parseNotificationSettings,
  type NotificationSettings,
  type NotificationSettingsPatch,
} from './model';

const URL = '/api/notification-settings';

async function parse(response: Response): Promise<NotificationSettings> {
  const settings = parseNotificationSettings(await response.json().catch(() => null));
  if (!settings) throw new HttpError('invalid response', response.status, 'unexpected_response');
  return settings;
}

/** The saved settings. Served on the PC and through the remote entrance. */
export async function loadNotificationSettings(): Promise<NotificationSettings> {
  return parse(await request(URL));
}

/** Saves the groups in `patch` and returns the whole saved value. */
export async function saveNotificationSettings(
  patch: NotificationSettingsPatch,
): Promise<NotificationSettings> {
  return parse(await request(URL, { method: 'PUT', json: patch }));
}
