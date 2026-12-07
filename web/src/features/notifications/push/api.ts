import { getJson, request } from '../../../shared/api/http';
import type { PushStatus } from './state';

const STATUS_URL = '/api/remote/push';
const SUBSCRIPTION_URL = '/api/remote/push/subscription';

/** Whether this session can subscribe, the public key to use, and whether it already has. */
export function getPushStatus(): Promise<PushStatus> {
  return getJson<PushStatus>(STATUS_URL);
}

/** Keep the browser's subscription (`PushSubscription.toJSON()`) for this device. */
export async function putPushSubscription(subscription: PushSubscriptionJSON): Promise<void> {
  await request(SUBSCRIPTION_URL, { method: 'PUT', json: subscription });
}

export async function deletePushSubscription(): Promise<void> {
  await request(SUBSCRIPTION_URL, { method: 'DELETE' });
}
