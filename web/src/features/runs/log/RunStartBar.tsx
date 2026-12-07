import { PlayIcon, SquareIcon } from 'lucide-react';
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { Agent } from '@/shared/model/agents';
import { AgentChoiceChip } from '@/shared/ui/agent/AgentChoiceChip';
import { Button } from '@/shared/ui/button';
import { ConfirmPanel } from '@/shared/ui/confirm-panel';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';

/**
 * What sits under the log while the owner (a card, or a request's planning run) has no live run.
 * One without a saved session offers Run (a new session); one with a saved session offers Resume.
 * Both choose the agent: the current one resumes the saved session, another one starts a new session
 * with the earlier run logs, and the button says so ("Change agent and resume"). The agent chip sits
 * left of the button on the same row, as in the Ask AI form. A queued run shows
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
  awaiting = false,
  answersBlocked = null,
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
  /** A request's plan that waits for the answer to a question it left: it is not a failure. */
  awaiting?: boolean;
  /** Why an answer could not resume the awaiting plan, when it could not. */
  answersBlocked?: string | null;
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
  const [pending, setPending] = useState<'start' | 'stop' | null>(null);
  const pendingRef = useRef(false);
  const [error, setError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [picked, setPicked] = useState<string | null>(null);
  const busy = pending !== null;
  const queued = mode === 'queued';
  const blocked = blockedBy !== null && !queued;
  const choosing = !queued && agents.length > 1;
  const current = agentId ?? agents[0]?.id ?? null;
  const selected =
    picked !== null && agents.some((agent) => agent.id === picked) ? picked : current;
  const changed = choosing && selected !== null && selected !== current;

  const start = async (outOfOrder = false) => {
    if (pendingRef.current || !(outOfOrder ? onStartOutOfOrder : onStart)) return;
    pendingRef.current = true;
    setPending('start');
    setError(null);
    try {
      const failure = await (outOfOrder
        ? onStartOutOfOrder?.()
        : onStart?.(changed ? (selected ?? undefined) : undefined));
      if (failure === null) {
        setConfirming(false);
        onStarted?.();
      } else {
        setError(failure || t('runLog.startFailed'));
      }
    } catch {
      setError(t('runLog.startFailed'));
    } finally {
      pendingRef.current = false;
      setPending(null);
    }
  };
  const cancel = async () => {
    if (pendingRef.current || !onStop) return;
    pendingRef.current = true;
    setPending('stop');
    setError(null);
    try {
      const failure = await onStop();
      if (failure !== null) setError(failure || t('runLog.stopFailed'));
    } catch {
      setError(t('runLog.stopFailed'));
    } finally {
      pendingRef.current = false;
      setPending(null);
    }
  };

  const startingDirect = pending === 'start' && !confirming;
  const label = t(labelKey(mode, changed));
  return (
    <div className="runlog-start flex flex-col gap-1.5" data-start-mode={mode}>
      {error && !confirming && (
        <p className="m-0 text-xs text-destructive" role="alert">
          {error}
        </p>
      )}
      {awaiting && !queued && (
        <p className="m-0 text-xs text-muted-foreground" role="status" data-awaiting-answer>
          {t('runLog.awaitingAnswer')}
        </p>
      )}
      {awaiting && !queued && answersBlocked && (
        <p className="m-0 text-xs text-destructive" role="alert">
          {t('runLog.answersBlocked', { reason: answersBlocked })}
        </p>
      )}
      {stopReason && !queued && !awaiting && (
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
      {!error && !blocked && !awaiting && hint && mode !== 'queued' && (
        <p className="m-0 text-xs text-muted-foreground">{t(hintKey(mode, changed))}</p>
      )}
      {/* Like the Ask AI form: the agent on the left, the button that starts it on the right. */}
      <div className="runlog-start__row" data-choosing={choosing || undefined}>
        {choosing && (
          <div className="runlog-start__agent">
            <AgentChoiceChip
              agents={agents}
              chosen={selected}
              title={t('runLog.agentLabel')}
              disabled={busy}
              variant="ghost"
              size="m"
              label={(agent) =>
                agent.id === current ? t('runLog.agentCurrent', { name: agent.name }) : agent.name
              }
              onChoose={setPicked}
            />
          </div>
        )}
        <Button
          type="button"
          size="m"
          className="runlog-start__button"
          busy={startingDirect}
          disabled={queued || busy || confirming || (blocked ? !onStartOutOfOrder : !onStart)}
          onClick={() => (blocked ? setConfirming(true) : void start())}
        >
          {startingDirect ? <SpinnerIcon size="inherit" /> : <PlayIcon aria-hidden="true" />}
          {label}
        </Button>
        {queued && onStop && (
          <Button
            type="button"
            size="m"
            iconOnly
            variant="destructive"
            busy={pending === 'stop'}
            disabled={busy}
            aria-label={t('runLog.stop')}
            title={t('runLog.stopNote')}
            onClick={() => void cancel()}
          >
            {pending === 'stop' ? (
              <SpinnerIcon size="inherit" />
            ) : (
              <SquareIcon aria-hidden="true" className="fill-current" />
            )}
          </Button>
        )}
      </div>
      {blocked && confirming && (
        <ConfirmPanel
          message={t('order.skipConfirm', { id: blockedBy })}
          error={error}
          confirmLabel={t('order.skipYes')}
          confirmIcon={PlayIcon}
          cancelLabel={t('order.skipNo')}
          busy={pending === 'start'}
          focusOnMount
          onConfirm={() => void start(true)}
          onCancel={() => {
            setError(null);
            setConfirming(false);
          }}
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
