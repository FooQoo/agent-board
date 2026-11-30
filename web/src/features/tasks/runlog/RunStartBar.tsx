import { PlayIcon, SquareIcon } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { ConfirmPanel } from '@/shared/ui/confirm-panel';

/**
 * What sits under the log while the card has no live run. A card that never ran, or has no saved
 * session, offers Run (a new session); one with a saved session offers Resume. A queued run shows
 * as a disabled Queued button with a stop beside it. Starting is the only thing this does: once the
 * run is queued or live the dialog swaps it for the message field.
 */
export function RunStartBar({
  mode,
  hint = true,
  onStart,
  onStartOutOfOrder,
  blockedBy = null,
  onStarted,
  onStop,
}: {
  mode: 'run' | 'resume' | 'queued';
  /** Say what the button will do, under it. */
  hint?: boolean;
  /** Starts the run; resolves to `null` when it was accepted, else the reason it was not. */
  onStart?: () => Promise<string | null>;
  /**
   * The card before this one in its epic that is not done. The card does not start; the person
   * may start it out of order, after a confirmation.
   */
  blockedBy?: number | null;
  /** Starts the run although `blockedBy` is not done; resolves like `onStart`. */
  onStartOutOfOrder?: () => Promise<string | null>;
  /** The start was accepted: the log reads on from the new run. */
  onStarted?: () => void;
  /** Stops (cancels) the queued run; resolves to `null` when it stopped, else the reason. */
  onStop?: () => Promise<string | null>;
}) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const queued = mode === 'queued';
  const blocked = blockedBy !== null && !queued;

  const start = async (outOfOrder = false) => {
    const begin = outOfOrder ? onStartOutOfOrder : onStart;
    if (!begin) return;
    setBusy(true);
    setError(null);
    setConfirming(false);
    const failure = await begin();
    if (failure === null) onStarted?.();
    else setError(failure || t('runLog.startFailed'));
    setBusy(false);
  };
  const cancel = async () => {
    if (!onStop) return;
    setBusy(true);
    const failure = await onStop();
    if (failure !== null) setError(failure || t('runLog.stopFailed'));
    setBusy(false);
  };

  const label = busy && !queued ? t('runLog.starting') : t(labelKey(mode));
  return (
    <div className="runlog-start flex flex-col gap-1.5" data-start-mode={mode}>
      {error && (
        <p className="m-0 text-xs text-destructive" role="alert">
          {error}
        </p>
      )}
      {blocked && (
        <p className="m-0 text-xs text-muted-foreground" role="status">
          {t('order.blocked', { id: blockedBy })}
        </p>
      )}
      {!error && !blocked && hint && mode !== 'queued' && (
        <p className="m-0 text-xs text-muted-foreground">
          {t(mode === 'resume' ? 'runLog.startResumeHint' : 'runLog.startNewHint')}
        </p>
      )}
      <div className="flex items-center gap-2">
        <Button
          type="button"
          size="m"
          className="h-10 min-w-0 flex-1"
          disabled={queued || busy || !onStart || blocked}
          onClick={() => void start()}
        >
          <PlayIcon aria-hidden="true" />
          {label}
        </Button>
        {queued && onStop && (
          <Button
            type="button"
            size="m"
            iconOnly
            variant="destructive"
            className="h-10 rounded-full"
            disabled={busy}
            aria-label={t('runLog.stop')}
            title={t('runLog.stopNote')}
            onClick={() => void cancel()}
          >
            <SquareIcon aria-hidden="true" className="fill-current" />
          </Button>
        )}
      </div>
      {blocked && onStartOutOfOrder && !confirming && (
        <Button
          type="button"
          size="m"
          variant="outline"
          className="h-10 min-w-0"
          disabled={busy}
          onClick={() => setConfirming(true)}
        >
          {t('order.skip')}
        </Button>
      )}
      {blocked && confirming && (
        <ConfirmPanel
          message={t('order.skipConfirm', { id: blockedBy })}
          confirmLabel={t('order.skipYes')}
          cancelLabel={t('order.skipNo')}
          busy={busy}
          focusOnMount
          onConfirm={() => void start(true)}
          onCancel={() => setConfirming(false)}
        />
      )}
    </div>
  );
}

function labelKey(mode: 'run' | 'resume' | 'queued'): string {
  if (mode === 'queued') return 'runLog.startQueued';
  return mode === 'resume' ? 'runLog.startResume' : 'runLog.startRun';
}
