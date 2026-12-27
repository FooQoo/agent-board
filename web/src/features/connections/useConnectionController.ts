import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { HttpError } from '../../shared/api/http';
import {
  getConnection,
  getDevices,
  removeDevice as deleteDevice,
  saveSettings,
  startConnection,
  stopConnection,
  type ConnectionSnapshot,
  type RegisteredDevice,
} from './api';
import type { ConnectionQr, ConnectionStatus } from './ui/connectionTypes';
import { queryKeys } from '../../shared/data/core/query-keys';
import { useReadQuery } from '../../shared/data/react';
import { useWrite } from '../../shared/data/react/use-write';
import { qrDataUrl } from './qr';
import { isProjectIdValue, phoneUrl } from './phoneUrl';

const POLL_MS = 1500;

/** What a write of the dialog does; one at a time. */
type ConnectionWrite =
  | { kind: 'connect'; snapshot: ConnectionSnapshot }
  | { kind: 'stop' }
  | { kind: 'device'; id: string };

/**
 * The state behind the connection dialog: it reads the status from the local API, saves the
 * settings, starts and stops.
 */
export function useConnectionController(open: boolean, projectId: string | null = null) {
  const { t } = useTranslation();
  const [snapshot, setSnapshot] = useState<ConnectionSnapshot | null>(null);
  const [devices, setDevices] = useState<RegisteredDevice[]>([]);
  const transientRef = useRef(false);
  const [error, setError] = useState<string | null>(null);

  // The status and the devices are two reads: a slow or failed device list never holds back the
  // status. When the list cannot be read the dialog keeps what it showed.
  const query = useReadQuery({
    queryKey: queryKeys.connection(),
    queryFn: getConnection,
    enabled: open || transientRef.current,
    refetchIntervalMs: POLL_MS,
  });
  const devicesQuery = useReadQuery({
    queryKey: queryKeys.connectionDevices(),
    queryFn: getDevices,
    enabled: open || transientRef.current,
    refetchIntervalMs: POLL_MS,
  });
  const { refetch, data: read, dataUpdatedAt } = query;
  const {
    refetch: refetchDevices,
    data: deviceList,
    dataUpdatedAt: devicesUpdatedAt,
  } = devicesQuery;
  const loadFailed = query.isError;

  // biome-ignore lint/correctness/useExhaustiveDependencies: every finished read applies, changed or not.
  useEffect(() => {
    if (read && !write.isPending) setSnapshot(read);
  }, [dataUpdatedAt]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: every finished read applies, changed or not.
  useEffect(() => {
    if (Array.isArray(deviceList) && !write.isPending) setDevices(deviceList);
  }, [devicesUpdatedAt]);
  // Only the status is awaited: a stalled device read must never keep a save pending. The device
  // list is refreshed on its own and applies when it arrives.
  const refresh = useCallback(async () => {
    void refetchDevices({ cancelRefetch: false }).then((read) => {
      if (Array.isArray(read.data)) setDevices(read.data);
    });
    const result = await refetch({ cancelRefetch: false });
    if (result.data) setSnapshot(result.data);
  }, [refetch, refetchDevices]);

  const status: ConnectionStatus | null = snapshot?.status ?? null;
  transientRef.current =
    status === 'starting' || status === 'reconnecting' || status === 'stopping';

  const messageOf = useCallback(
    (cause: unknown): string => {
      if (cause instanceof HttpError) {
        switch (cause.code) {
          case 'revision_conflict':
            return t('monitorConnectionPc.error.conflict');
          case 'save_failed':
            return t('monitorConnectionPc.error.saveFailed');
          case 'invalid_provider':
            return t('monitorConnectionPc.error.invalid');
          case 'invalid_value':
            return t('monitorConnectionPc.error.invalid');
          case 'settings_unreadable':
            return t('monitorConnectionPc.error.unreadable');
          case 'start_failed':
            return t('monitorConnectionPc.error.startFailed');
          case 'device_not_found':
            return t('monitorConnectionPc.error.deviceNotFound');
          default:
            return t('monitorConnectionPc.error.unreachable');
        }
      }
      return t('monitorConnectionPc.error.unreachable');
    },
    [t],
  );

  // One write at a time: a second submit while one is on its way is dropped. A failure says why;
  // after a failed save only the status is read again (the device list is never awaited).
  const write = useWrite<void, ConnectionWrite>({
    mutationKey: ['connection-write'],
    mutationFn: async (op) => {
      if (op.kind === 'stop') setSnapshot(await stopConnection());
      else if (op.kind === 'device') setDevices(await deleteDevice(op.id));
      else {
        let next = await saveSettings({
          enabled: true,
          revision: op.snapshot.revision,
          provider: 'tailscale',
        });
        setSnapshot(next);
        const running =
          next.status === 'starting' || next.status === 'ready' || next.status === 'reconnecting';
        // A save changes only what is stored, never a live connection: start one when none runs.
        if (!running) next = await startConnection();
        setSnapshot(next);
      }
    },
    onMutate: () => setError(null),
    onError: async (cause, op) => {
      setError(messageOf(cause));
      // The server may hold newer settings after a conflict; show what is really saved.
      if (op.kind === 'connect') await refresh();
      // The device may already be gone; show what is really registered.
      else if (op.kind === 'device')
        try {
          setDevices(await getDevices());
        } catch {
          // Left as it was.
        }
    },
  });
  const { mutate, isWriting } = write;
  const saving = write.isPending;

  const connect = useCallback(() => {
    if (isWriting()) return;
    if (!snapshot) {
      setError(t('monitorConnectionPc.error.unreachable'));
      return;
    }
    mutate({ kind: 'connect', snapshot });
  }, [snapshot, t, isWriting, mutate]);
  const stop = useCallback(() => {
    if (!isWriting()) mutate({ kind: 'stop' });
  }, [isWriting, mutate]);
  const removeRegisteredDevice = useCallback(
    (id: string) => {
      if (!isWriting()) mutate({ kind: 'device', id });
    },
    [isWriting, mutate],
  );

  // The QR code and the copied URL are the same address, and both need the selected project.
  const url = useMemo(
    () => (snapshot?.status === 'ready' ? phoneUrl(snapshot.url, projectId) : null),
    [snapshot, projectId],
  );
  // The server sends the passcode only while the connection is ready; show nothing otherwise.
  const passcode = snapshot?.status === 'ready' ? (snapshot.passcode ?? null) : null;
  const qr: ConnectionQr | null = useMemo(() => (url ? { src: qrDataUrl(url) } : null), [url]);

  // The failure reason is a fixed code, never a message from the network.
  const failure =
    snapshot?.status === 'failed' && snapshot.failure
      ? t(`monitorConnectionPc.failure.${snapshot.failure}`)
      : null;

  const shown: ConnectionStatus = status ?? 'disabled';

  return {
    ready: snapshot !== null,
    loadFailed,
    status: shown,
    devices,
    removeDevice: removeRegisteredDevice,
    url,
    projectSelected: isProjectIdValue(projectId),
    passcode,
    qr,
    error: error ?? failure ?? (loadFailed ? t('monitorConnectionPc.error.unreachable') : null),
    saving,
    connect,
    stop,
  };
}
