import { BotIcon, PlayIcon, SquareIcon } from 'lucide-react';
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { Agent } from '@/shared/api/agents';
import { Button } from '@/shared/ui/button';
import { ConfirmPanel } from '@/shared/ui/confirm-panel';

/**
 * What sits under the log while the owner (a card, or a request's planning run) has no live run.
 * One without a saved session offers Run (a new session); one with a saved session offers Resume.
 * Both choose the agent: the current one resumes the saved session, another one starts a new session
 * with the earlier run logs, and the button says so ("Change agent and resume"). A queued run shows
 * as a disabled Queued button with a stop beside it. Starting is the only thing this does: once the
 * run is queued or live the dialog swaps it for the message field.
 */
export function RunStartBar({
  mode,
  waitingReason,
  hint = true,
  agents = [],
  agentId = null,
  stopReason = null,
  onStart,
  onStartOutOfOrder,
  blockedBy = null,
  onStarted,
  onStop,
}: {
  mode: 'run' | 'resume' | 'queued';
  waitingReason?: string;
  /** Say what the button will do, under it. */
  hint?: boolean;
  /** The agents that can run the card (live, with the execution role and a tool), in ID order. */
  agents?: readonly Agent[];
  /** The agent that runs the card now; the choice starts on it. */
  agentId?: string | null;
  /** Why the run stopped, in the person's words, when it did. */
  stopReason?: string | null;
  /**
   * Starts the run; resolves to `null` when it was accepted, else the reason it was not. It gets the
   * chosen agent's ID only when it is not the current one.
   */
  onStart?: (agentId?: string) => Promise<string | null>;
  /**
   * The card before this one in its epic that is not done. The same button starts the card out of
   * order, after a confirmation.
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
  const selectId = useId();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [picked, setPicked] = useState<string | null>(null);
  const queued = mode === 'queued';
  const blocked = blockedBy !== null && !queued;
  const choosing = !queued && agents.length > 1;
  const current = agentId ?? agents[0]?.id ?? null;
  const selected =
    picked !== null && agents.some((agent) => agent.id === picked) ? picked : current;
  const changed = choosing && selected !== null && selected !== current;

  const start = async (outOfOrder = false) => {
    if (!(outOfOrder ? onStartOutOfOrder : onStart)) return;
    setBusy(true);
    setError(null);
    setConfirming(false);
    const failure = await (outOfOrder
      ? onStartOutOfOrder?.()
      : onStart?.(changed ? (selected ?? undefined) : undefined));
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

  const label = busy && !queued ? t('runLog.starting') : t(labelKey(mode, changed));
  return (
    <div className="runlog-start flex flex-col gap-1.5" data-start-mode={mode}>
      {error && (
        <p className="m-0 text-xs text-destructive" role="alert">
          {error}
        </p>
      )}
      {stopReason && !queued && (
        <p className="m-0 text-xs text-muted-foreground" role="status">
          {stopReason}
        </p>
      )}
      {queued && waitingReason && (
        <p className="m-0 text-xs text-muted-foreground" role="status">
          {waitingReason}
        </p>
      )}
      {blocked && (
        <p className="m-0 text-xs text-muted-foreground" role="status">
          {t('order.blocked', { id: blockedBy })}
        </p>
      )}
      {choosing && (
        <div className="runlog-start__agent">
          <BotIcon className="runlog-start__agent-icon" aria-hidden="true" />
          <label className="runlog-start__agent-label" htmlFor={selectId}>
            {t('runLog.agentLabel')}
          </label>
          <select
            id={selectId}
            className="runlog-start__agent-select"
            value={selected ?? ''}
            disabled={busy}
            onChange={(event) => setPicked(event.target.value)}
          >
            {agents.map((agent) => (
              <option key={agent.id} value={agent.id}>
                {agent.id === current ? t('runLog.agentCurrent', { name: agent.name }) : agent.name}
              </option>
            ))}
          </select>
        </div>
      )}
      {!error && !blocked && hint && mode !== 'queued' && (
        <p className="m-0 text-xs text-muted-foreground">{t(hintKey(mode, changed))}</p>
      )}
      <div className="flex items-center gap-2">
        <Button
          type="button"
          size="m"
          className="h-10 min-w-0 flex-1"
          disabled={queued || busy || confirming || (blocked ? !onStartOutOfOrder : !onStart)}
          onClick={() => (blocked ? setConfirming(true) : void start())}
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

function labelKey(mode: 'run' | 'resume' | 'queued', changed: boolean): string {
  if (mode === 'queued') return 'runLog.startQueued';
  if (changed) return 'runLog.startChangeAgent';
  return mode === 'resume' ? 'runLog.startResume' : 'runLog.startRun';
}

function hintKey(mode: 'run' | 'resume' | 'queued', changed: boolean): string {
  if (changed) return 'runLog.startChangeHint';
  return mode === 'resume' ? 'runLog.startResumeHint' : 'runLog.startNewHint';
}
