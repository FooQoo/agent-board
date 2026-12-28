import { getJson, writeJson } from '../../shared/api/http';
import type { ConnectionStatus } from './ui/connectionProgress';

/** The fixed reasons a start can fail; the server never sends anything else. */
export type FailureCode =
  | 'internal'
  | 'config_unreadable'
  | 'config_invalid'
  | 'tailscale_not_installed'
  | 'tailscale_not_logged_in'
  | 'tailscale_https_disabled'
  | 'tailscale_serve_failed'
  | 'tailscale_serve_busy';

/** How the phone reaches the board: Tailscale is the only way. */
export type Provider = 'tailscale';

/**
 * What `GET /api/monitor-connections` returns. The passcode is in it, for the PC to show, while
 * the connection is ready.
 */
export interface ConnectionSnapshot {
  status: ConnectionStatus;
  url: string | null;
  revision: number;
  settings: {
    enabled: boolean;
    provider: Provider;
  };
  /** The provider of the connection that is starting, ready or reconnecting; null when none runs.
   * It can differ from `settings.provider`, which is only what is saved. */
  activeProvider: Provider | null;
  failure: FailureCode | null;
  /** The 4-digit passcode of the running connection; absent unless the status is `ready`. */
  passcode?: string;
}

const BASE = '/api/monitor-connections';

/** A phone or browser registered with the passcode. Never carries the device token. */
export interface RegisteredDevice {
  id: string;
  /** A short name made from the browser's User-Agent, such as "iPhone / Safari". */
  label: string;
  /** RFC 3339 times. */
  createdAt: string;
  lastSeenAt: string;
}

function request<T = ConnectionSnapshot>(
  path: string,
  init: { method: 'GET' | 'PUT' | 'POST' | 'DELETE'; body?: unknown },
): Promise<T> {
  return init.method === 'GET' ? getJson<T>(path) : writeJson<T>(init.method, path, init.body);
}

export const getConnection = () => request(BASE, { method: 'GET' });

export interface SettingsInput {
  enabled: boolean;
  revision: number;
  /** The way to connect; left out, the saved one is kept. */
  provider?: Provider;
}

export const saveSettings = (input: SettingsInput) =>
  request(`${BASE}/settings`, { method: 'PUT', body: input });

/** Starts the Tailscale entrance with the saved settings. */
export const startConnection = () => request(`${BASE}/start`, { method: 'POST' });

export const stopConnection = () => request(`${BASE}/stop`, { method: 'POST' });

/** The registered devices, the one used last first. */
export const getDevices = async () =>
  (await request<{ devices: RegisteredDevice[] }>(`${BASE}/devices`, { method: 'GET' })).devices;

/** Unregisters a device: its live sessions end at once. Resolves to the devices that are left. */
export const removeDevice = async (id: string) =>
  (
    await request<{ devices: RegisteredDevice[] }>(`${BASE}/devices/${encodeURIComponent(id)}`, {
      method: 'DELETE',
      body: {},
    })
  ).devices;
