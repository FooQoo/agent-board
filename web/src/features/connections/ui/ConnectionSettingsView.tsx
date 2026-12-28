import { useEffect, useState, type FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { LockIcon } from 'lucide-react';
import { Button, CloseButton } from '@/shared/ui/button';
import { DialogActions } from '@/shared/ui/dialog-actions';
import { Dialog, DialogContent, DialogTitle } from '@/shared/ui/dialog';
import { IconLabel } from '@/shared/ui/icon-label';
import { restoreBoardFocus } from '../../../shared/lib/modals/modalSwitch';
import { useExclusiveModal } from '../../../shared/lib/modals/useExclusiveModal';
import '../../../shared/styles/modal.css';
import './connection.css';
import { progressText } from './connectionProgress';
import type { ConnectionDevice, ConnectionQr, ConnectionStatus } from './connectionTypes';
import { ConnectionDevices } from './ConnectionDevices';
import { ConnectionReadySteps, ConnectionSetupSteps } from './ConnectionSteps';

export type { ConnectionDevice, ConnectionQr, ConnectionStatus };

export interface ConnectionSettingsViewProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Where the focus goes when the dialog closes (the settings button of the header). */
  restoreFocusRef?: { current: HTMLElement | null };
  status: ConnectionStatus;
  /** The phone URL of the selected project, known once the connection is ready and a project is selected. */
  url?: string | null;
  /** A project is selected; without one the QR code is not made and the copy is off. */
  projectSelected?: boolean;
  /** The 4-digit passcode the phone enters, known once the connection is ready. */
  passcode?: string | null;
  qr?: ConnectionQr | null;
  /** The phones registered with the passcode; they open the board without it. */
  devices?: ConnectionDevice[];
  /** Unregister a phone: its sessions end at once. */
  onRemoveDevice?: (id: string) => void;
  /** A message about the last start or save, shown with the form. */
  error?: string | null;
  /** A save or stop request is in flight. */
  saving?: boolean;
  /** Save the settings and start. */
  onConnect: () => void;
  onStop: () => void;
}

/**
 * The PC dialog that sets up, shows and stops the Tailscale phone connection. Only a ready
 * connection shows the connected view; every other status shows the setup, with the progress text
 * in the place of the step while a start or a stop is under way.
 */
export function ConnectionSettingsView({
  open,
  onOpenChange,
  restoreFocusRef,
  status,
  url = null,
  projectSelected = true,
  passcode = null,
  qr = null,
  devices = [],
  onRemoveDevice,
  error = null,
  saving = false,
  onConnect,
  onStop,
}: ConnectionSettingsViewProps) {
  const { t } = useTranslation();
  const [copied, setCopied] = useState(false);
  const [devicesOpen, setDevicesOpen] = useState(false);

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 2000);
    return () => window.clearTimeout(timer);
  }, [copied]);

  const connected = status === 'ready';
  const busy =
    saving || status === 'starting' || status === 'reconnecting' || status === 'stopping';
  // Stop waits for its own write, or for the connection to go down.
  const stopping = saving || status === 'stopping';
  const progress = progressText(status, t);
  // The list is shown in place of the connected view, so the dialog keeps its size.
  const showDevices = devicesOpen && connected;
  const message = status === 'failed' ? (error ?? t('monitorConnection.failedTitle')) : error;

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (busy) return;
    onConnect();
  };

  const copyUrl = () => {
    if (!url) return;
    void navigator.clipboard?.writeText(url).then(
      () => setCopied(true),
      () => setCopied(false),
    );
  };

  useExclusiveModal(open, {
    onClose: () => onOpenChange(false),
    getBoardFocus: () => restoreFocusRef?.current ?? null,
  });

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        className={`modal connection-dialog${connected ? '' : ' connection-dialog--setup'}`}
        showCloseButton={false}
        aria-describedby={undefined}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          restoreBoardFocus(restoreFocusRef?.current ?? null);
        }}
      >
        <div className="modal__header">
          <DialogTitle className="modal__title">{t('monitorConnection.title')}</DialogTitle>
          <CloseButton
            className="modal__close connection-dialog__close"
            aria-label={t('dialog.close')}
            onClick={() => onOpenChange(false)}
          />
        </div>

        <p
          className={`connection-dialog__state${connected ? ' connection-dialog__state--on' : ''}`}
          role={connected ? 'status' : undefined}
        >
          <span className="connection-dialog__dot" aria-hidden="true" />
          {connected ? t('monitorConnection.statusOn') : t('monitorConnection.statusOff')}
          {connected && devices.length > 0 && !showDevices && (
            <Button
              type="button"
              variant="ghost"
              size="s"
              className="connection-dialog__devices-link"
              onClick={() => setDevicesOpen(true)}
            >
              {t('monitorConnection.devices.open', { count: devices.length })}
            </Button>
          )}
        </p>
        {!showDevices && <p className="connection-dialog__intro">{t('monitorConnection.intro')}</p>}

        {showDevices ? (
          <ConnectionDevices
            devices={devices}
            busy={busy}
            onRemove={onRemoveDevice}
            onBack={() => setDevicesOpen(false)}
          />
        ) : connected ? (
          <div className="connection-dialog__main">
            <div className="connection-dialog__body">
              <ConnectionReadySteps
                qr={qr}
                projectSelected={projectSelected}
                copyable={Boolean(url)}
                passcode={passcode}
                copied={copied}
                onCopy={copyUrl}
              />
            </div>
            <div className="connection-dialog__footer">
              <p className="connection-dialog__notice">
                <LockIcon aria-hidden="true" />
                {t('monitorConnection.protectNotice')}
              </p>
              <DialogActions>
                <Button
                  type="button"
                  variant="outline"
                  className="connection-dialog__stop"
                  busy={stopping}
                  disabled={busy}
                  onClick={onStop}
                >
                  <IconLabel busy={stopping}>{t('monitorConnection.stop')}</IconLabel>
                </Button>
              </DialogActions>
            </div>
          </div>
        ) : (
          <form className="connection-dialog__main" onSubmit={submit} noValidate>
            <div className="connection-dialog__body">
              {progress ? (
                <div className="connection-dialog__progress" role="status">
                  <h3>{progress.title}</h3>
                  <p>{progress.body}</p>
                </div>
              ) : (
                <ConnectionSetupSteps />
              )}
            </div>
            <div className="connection-dialog__footer connection-dialog__footer--end">
              {message && (
                <p className="connection-dialog__error" role="alert">
                  {message}
                </p>
              )}
              <DialogActions>
                <Button type="submit" className="connection-dialog__submit" busy={busy}>
                  <IconLabel busy={busy}>{t('monitorConnection.save')}</IconLabel>
                </Button>
              </DialogActions>
            </div>
          </form>
        )}
      </DialogContent>
    </Dialog>
  );
}
