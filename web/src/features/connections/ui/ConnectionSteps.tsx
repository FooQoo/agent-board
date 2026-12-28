import { useId, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import './connection.css';
import type { ConnectionQr } from './connectionTypes';

/** One numbered step: a green number and its name, then what the step holds. */
function Step({
  number,
  title,
  titleId,
  children,
}: {
  number: number;
  title: string;
  titleId?: string;
  children: ReactNode;
}) {
  return (
    <li className="connection-dialog__step">
      <h3 className="connection-dialog__step-head" id={titleId}>
        <span className="connection-dialog__step-number" aria-hidden="true">
          {number}
        </span>
        {title}
      </h3>
      {children}
    </li>
  );
}

/** The first setup: Tailscale has one step and no token or domain. */
export function ConnectionSetupSteps() {
  const { t } = useTranslation();
  return (
    <ol className="connection-dialog__steps">
      <Step number={1} title={t('monitorConnection.tailscale.title')}>
        <p className="connection-dialog__step-text">{t('monitorConnection.tailscale.body')}</p>
        <p
          className="connection-dialog__step-text connection-dialog__step-text--note"
          data-testid="tailscale-note"
        >
          {t('monitorConnection.tailscale.note')}
        </p>
      </Step>
    </ol>
  );
}

export interface ConnectionReadyStepsProps {
  qr?: ConnectionQr | null;
  /** A project is selected. Without one nothing stands in for the QR code, and the copy is off. */
  projectSelected?: boolean;
  /** There is an address to copy. */
  copyable?: boolean;
  /** The 4-digit passcode the phone enters; nothing is shown in its place before it is known. */
  passcode?: string | null;
  /** The URL was just copied. */
  copied: boolean;
  onCopy: () => void;
}

/** The two steps once the connection is up: scan the QR code, then enter the passcode. */
export function ConnectionReadySteps({
  qr,
  projectSelected = true,
  copyable = true,
  passcode,
  copied,
  onCopy,
}: ConnectionReadyStepsProps) {
  const { t } = useTranslation();
  const passcodeTitle = useId();
  return (
    <ol className="connection-dialog__steps">
      <Step number={1} title={t('monitorConnection.qrTitle')}>
        <p className="connection-dialog__step-text">{t('monitorConnection.qrBody')}</p>
        {qr && (
          <figure className="connection-dialog__qr">
            <img src={qr.src} alt={t('monitorConnection.qrAlt')} />
            {qr.sample && (
              <figcaption className="connection-dialog__qr-note">
                {t('monitorConnection.qrSample')}
              </figcaption>
            )}
          </figure>
        )}
        {!projectSelected && (
          <p className="connection-dialog__step-text" data-testid="project-needed">
            {t('dataLayerConnection.projectNeeded')}
          </p>
        )}
        <div className="connection-dialog__copy">
          <Button type="button" variant="outline" disabled={!copyable} onClick={onCopy}>
            {t('monitorConnection.copy')}
          </Button>
          {copied && (
            <span className="connection-dialog__copied" role="status">
              {t('monitorConnection.copied')}
            </span>
          )}
        </div>
      </Step>
      <Step number={2} title={t('monitorConnection.passcodeTitle')} titleId={passcodeTitle}>
        <p className="connection-dialog__step-text">{t('monitorConnection.passcodeBody')}</p>
        {passcode && (
          <div
            className="connection-dialog__passcode"
            role="group"
            aria-labelledby={passcodeTitle}
            data-testid="passcode"
          >
            {passcode}
          </div>
        )}
        <p className="connection-dialog__step-text">{t('monitorConnection.passcodeNote')}</p>
      </Step>
    </ol>
  );
}
