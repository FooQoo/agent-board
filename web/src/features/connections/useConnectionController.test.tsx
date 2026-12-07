import { act, cleanup, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { HttpError } from '../../shared/api/http';
import type { ConnectionSnapshot, RegisteredDevice } from './api';

const api = vi.hoisted(() => ({
  getConnection: vi.fn(),
  getDevices: vi.fn(),
  saveSettings: vi.fn(),
  startConnection: vi.fn(),
  stopConnection: vi.fn(),
  removeDevice: vi.fn(),
}));

vi.mock('./api', async (importOriginal) => ({
  ...(await importOriginal<typeof import('./api')>()),
  ...api,
}));

import { useConnectionController } from './useConnectionController';

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const snapshot = (over: Partial<ConnectionSnapshot> = {}): ConnectionSnapshot => ({
  status: 'disabled',
  url: null,
  revision: 1,
  settings: { enabled: false, provider: 'ngrok', domain: null },
  activeProvider: null,
  domainEnv: null,
  tokenConfigured: true,
  tokenSource: 'keychain',
  keychainAvailable: true,
  keychainTokenSaved: true,
  failure: null,
  ...over,
});

const device: RegisteredDevice = {
  id: 'd1',
  label: 'iPhone / Safari',
  createdAt: '2026-01-01T00:00:00Z',
  lastSeenAt: '2026-01-01T00:00:00Z',
};

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

describe('useConnectionController', () => {
  it('applies the status and connects while the device list never arrives', async () => {
    api.getConnection.mockResolvedValue(snapshot());
    api.getDevices.mockReturnValue(new Promise(() => {}));
    const next = snapshot({ status: 'ready', revision: 2 });
    api.saveSettings.mockResolvedValue(next);
    const { result } = renderHook(() => useConnectionController(true));
    await waitFor(() => expect(result.current.ready).toBe(true));
    expect(result.current.devices).toEqual([]);
    act(() => result.current.connect({ provider: 'ngrok', token: '', save: false, domain: '' }));
    await waitFor(() => expect(api.saveSettings).toHaveBeenCalled());
    await waitFor(() => expect(result.current.saving).toBe(false));
    expect(result.current.error).toBeNull();
  });

  it('keeps the devices it showed when a later device read fails', async () => {
    api.getConnection.mockResolvedValue(snapshot());
    api.getDevices.mockResolvedValueOnce([device]).mockRejectedValue(new Error('down'));
    const { result } = renderHook(() => useConnectionController(true));
    await waitFor(() => expect(result.current.devices).toEqual([device]));
    await waitFor(() => expect(api.getDevices.mock.calls.length).toBeGreaterThan(1), {
      timeout: 4000,
    });
    expect(result.current.ready).toBe(true);
    expect(result.current.devices).toEqual([device]);
  });

  it('stops saving after a failed save once the status is read, though devices never arrive', async () => {
    api.getConnection.mockResolvedValue(snapshot());
    api.getDevices.mockReturnValue(new Promise(() => {}));
    api.saveSettings.mockRejectedValue(new Error('down'));
    const { result } = renderHook(() => useConnectionController(true));
    await waitFor(() => expect(result.current.ready).toBe(true));
    act(() => result.current.connect({ provider: 'ngrok', token: '', save: false, domain: '' }));
    await waitFor(() => expect(result.current.saving).toBe(false));
    expect(api.saveSettings).toHaveBeenCalled();
    expect(result.current.error).not.toBeNull();
  });

  it('drops a second submit while a save is on its way', async () => {
    api.getConnection.mockResolvedValue(snapshot());
    api.getDevices.mockResolvedValue([]);
    const gate = deferred<ConnectionSnapshot>();
    api.saveSettings.mockReturnValue(gate.promise);
    api.startConnection.mockResolvedValue(snapshot({ status: 'ready' }));
    const { result } = renderHook(() => useConnectionController(true));
    await waitFor(() => expect(result.current.ready).toBe(true));
    act(() => {
      result.current.connect({ provider: 'ngrok', token: '', save: false, domain: '' });
      result.current.connect({ provider: 'ngrok', token: '', save: false, domain: '' });
    });
    await waitFor(() => expect(result.current.saving).toBe(true));
    gate.resolve(snapshot({ status: 'ready', revision: 2 }));
    await waitFor(() => expect(result.current.saving).toBe(false));
    expect(api.saveSettings).toHaveBeenCalledTimes(1);
  });

  it('shows the fixed message of a refused stop and applies the stopped status on success', async () => {
    api.getConnection.mockResolvedValue(snapshot({ status: 'ready' }));
    api.getDevices.mockResolvedValue([]);
    api.stopConnection
      .mockRejectedValueOnce(new HttpError('failed', 500, 'start_failed'))
      .mockResolvedValueOnce(snapshot({ status: 'disabled' }));
    const { result } = renderHook(() => useConnectionController(true));
    await waitFor(() => expect(result.current.status).toBe('ready'));
    act(() => result.current.stop());
    await waitFor(() => expect(result.current.error).not.toBeNull());
    expect(result.current.saving).toBe(false);
    act(() => result.current.stop());
    await waitFor(() => expect(result.current.status).toBe('disabled'));
    expect(result.current.error).toBeNull();
  });

  it('reads the devices again after a failed removal', async () => {
    api.getConnection.mockResolvedValue(snapshot());
    api.getDevices.mockResolvedValue([device]);
    api.removeDevice.mockRejectedValue(new HttpError('failed', 404, 'device_not_found'));
    const { result } = renderHook(() => useConnectionController(true));
    await waitFor(() => expect(result.current.devices).toEqual([device]));
    api.getDevices.mockResolvedValue([]);
    act(() => result.current.removeDevice('d1'));
    await waitFor(() => expect(result.current.devices).toEqual([]));
    expect(result.current.error).not.toBeNull();
  });
  it('connects with Tailscale without a token or a domain', async () => {
    api.getConnection.mockResolvedValue(
      snapshot({ tokenConfigured: false, keychainTokenSaved: false, tokenSource: null }),
    );
    api.getDevices.mockResolvedValue([]);
    api.saveSettings.mockResolvedValue(
      snapshot({
        revision: 2,
        settings: { enabled: true, provider: 'tailscale', domain: null },
      }),
    );
    api.startConnection.mockResolvedValue(snapshot({ status: 'starting', revision: 2 }));
    const { result } = renderHook(() => useConnectionController(true));
    await waitFor(() => expect(result.current.ready).toBe(true));
    act(() =>
      result.current.connect({
        provider: 'tailscale',
        token: 'left-over',
        save: true,
        domain: 'old.ngrok-free.dev',
      }),
    );
    await waitFor(() => expect(api.startConnection).toHaveBeenCalled());
    expect(api.saveSettings).toHaveBeenCalledWith({
      enabled: true,
      revision: 1,
      provider: 'tailscale',
    });
    expect(api.startConnection).toHaveBeenCalledWith(null, false);
    expect(result.current.error).toBeNull();
  });

  it('still asks for the token with ngrok when none is held', async () => {
    api.getConnection.mockResolvedValue(
      snapshot({ tokenConfigured: false, keychainTokenSaved: false, tokenSource: null }),
    );
    api.getDevices.mockResolvedValue([]);
    const { result } = renderHook(() => useConnectionController(true));
    await waitFor(() => expect(result.current.ready).toBe(true));
    act(() => result.current.connect({ provider: 'ngrok', token: '', save: false, domain: '' }));
    await waitFor(() => expect(result.current.error).not.toBeNull());
    expect(api.saveSettings).not.toHaveBeenCalled();
  });
  it('starts the new connection when the provider changes while another is running', async () => {
    const running = snapshot({
      status: 'ready',
      activeProvider: 'ngrok',
      settings: { enabled: true, provider: 'ngrok', domain: null },
    });
    api.getConnection.mockResolvedValue(running);
    api.getDevices.mockResolvedValue([]);
    api.saveSettings.mockResolvedValue(
      snapshot({
        status: 'ready',
        revision: 2,
        activeProvider: 'ngrok',
        settings: { enabled: true, provider: 'tailscale', domain: null },
      }),
    );
    api.startConnection.mockResolvedValue(snapshot({ status: 'starting', revision: 2 }));
    const { result } = renderHook(() => useConnectionController(true));
    await waitFor(() => expect(result.current.ready).toBe(true));
    act(() =>
      result.current.connect({ provider: 'tailscale', token: '', save: false, domain: '' }),
    );
    await waitFor(() => expect(api.startConnection).toHaveBeenCalledWith(null, false));
  });

  it('starts ngrok again with the saved token when switching back from Tailscale', async () => {
    api.getConnection.mockResolvedValue(
      snapshot({
        status: 'ready',
        activeProvider: 'tailscale',
        settings: { enabled: true, provider: 'tailscale', domain: null },
      }),
    );
    api.getDevices.mockResolvedValue([]);
    api.saveSettings.mockResolvedValue(
      snapshot({
        status: 'ready',
        revision: 2,
        activeProvider: 'tailscale',
        settings: { enabled: true, provider: 'ngrok', domain: null },
      }),
    );
    api.startConnection.mockResolvedValue(snapshot({ status: 'starting', revision: 2 }));
    const { result } = renderHook(() => useConnectionController(true));
    await waitFor(() => expect(result.current.ready).toBe(true));
    act(() => result.current.connect({ provider: 'ngrok', token: '', save: false, domain: '' }));
    await waitFor(() => expect(api.startConnection).toHaveBeenCalledWith(null, false));
  });

  it('starts the chosen provider on a retry after a failed start left the old one running', async () => {
    const before = snapshot({
      status: 'ready',
      activeProvider: 'ngrok',
      settings: { enabled: true, provider: 'ngrok', domain: null },
    });
    // The provider is saved, but the old connection is still the one running.
    const saved = snapshot({
      status: 'ready',
      revision: 2,
      activeProvider: 'ngrok',
      settings: { enabled: true, provider: 'tailscale', domain: null },
    });
    api.getConnection.mockResolvedValueOnce(before).mockResolvedValue(saved);
    api.getDevices.mockResolvedValue([]);
    api.saveSettings.mockResolvedValue(saved);
    api.startConnection
      .mockRejectedValueOnce(new Error('network'))
      .mockResolvedValue(snapshot({ status: 'starting', revision: 2 }));
    const { result } = renderHook(() => useConnectionController(true));
    await waitFor(() => expect(result.current.ready).toBe(true));
    const draft = { provider: 'tailscale', token: '', save: false, domain: '' } as const;
    act(() => result.current.connect(draft));
    await waitFor(() => expect(result.current.error).not.toBeNull());
    expect(api.startConnection).toHaveBeenCalledTimes(1);
    // The saved provider now equals the draft's, yet the one running is still ngrok.
    await waitFor(() => expect(result.current.saving).toBe(false));
    act(() => result.current.connect(draft));
    await waitFor(() => expect(api.startConnection).toHaveBeenCalledTimes(2));
  });

  it('does not restart a running connection when only a setting other than the provider is saved', async () => {
    api.getConnection.mockResolvedValue(
      snapshot({
        status: 'ready',
        activeProvider: 'ngrok',
        settings: { enabled: true, provider: 'ngrok', domain: null },
      }),
    );
    api.getDevices.mockResolvedValue([]);
    api.saveSettings.mockResolvedValue(
      snapshot({
        status: 'ready',
        revision: 2,
        activeProvider: 'ngrok',
        settings: { enabled: true, provider: 'ngrok', domain: 'a.ngrok-free.dev' },
      }),
    );
    const { result } = renderHook(() => useConnectionController(true));
    await waitFor(() => expect(result.current.ready).toBe(true));
    act(() =>
      result.current.connect({
        provider: 'ngrok',
        token: '',
        save: false,
        domain: 'a.ngrok-free.dev',
      }),
    );
    await waitFor(() => expect(api.saveSettings).toHaveBeenCalled());
    await waitFor(() => expect(result.current.saving).toBe(false));
    expect(api.startConnection).not.toHaveBeenCalled();
  });
});
