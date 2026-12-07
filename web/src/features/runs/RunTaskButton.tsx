import { LoaderIcon, PlayIcon, ScrollTextIcon } from 'lucide-react';
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';
import type { TaskSummary } from '../../shared/model/types';
import { type EpicRun, cannotStart, runNote, startRun } from './epicRun';
import { isOpenEndedEpic } from '../../shared/model/openEndedEpic';
import { EpicRunLog } from './log/EpicRunLog';
import { useOpenRunLog } from '@/shared/lib/run-log/openRunLog';
import { RunLoadingButton } from './RunLoadingButton';
import { RunTaskLog } from './RunTaskLog';
import { type BoardRun, hasCardRun, isRunActive, neverRan, startBoardRun } from './runApi';
import { type RunSeed, useAgentHasTool, useBoardRun, useCardEpicRun } from './useRunTaskReads';

export type { BoardRun } from './runApi';

/**
 * Whether the card belongs to an epic that has never run: the epic has no run yet, and the card is
 * one of the epic's cards that are not done.
 */
export function isCardOfIdleEpic(run: EpicRun | null, taskId: number): boolean {
  return (
    run !== null && run.state === 'idle' && !run.hasRun && run.remainingTaskIds.includes(taskId)
  );
}

/**
 * A one-line account of how the latest run ended, or `null` while there is none. The button is
 * only shown for a task that is not done, so a run that ended did not finish the task.
 */
export function runOutcomeNote(run: BoardRun, ja: boolean): string | null {
  if (run.state !== 'ended') return null;
  if (run.deniedTools.length > 0) {
    const tools = run.deniedTools.join(', ');
    return ja
      ? `許可待ちで止まりました(${tools} が拒否されました)`
      : `Stopped waiting for approval (${tools} was denied)`;
  }
  if (run.exitCode === null) {
    return ja ? 'プロセスが途中で終了しました' : 'The process was terminated';
  }
  if (run.exitCode !== 0) {
    return ja ? `終了コード ${run.exitCode} で終了しました` : `Exited with status ${run.exitCode}`;
  }
  return ja
    ? '終了コード 0 で終了しましたが、タスクは完了していません'
    : 'Exited 0 without finishing the task';
}

export function RunTaskButton({
  projectId,
  task,
  disabled,
  compact = false,
  seed,
}: {
  projectId: string | null;
  task: TaskSummary;
  disabled?: boolean;
  compact?: boolean;
  /**
   * What the card's Detail carries for the button. Given, the button shows at once and reads
   * nothing until it needs a fresh answer; `null` while the Detail is still on its way, when the
   * button waits for it; left out, the button reads what it needs itself.
   */
  seed?: RunSeed | null;
}) {
  const { t, i18n } = useTranslation();
  const ja = i18n.language.startsWith('ja');
  const [logOpen, setLogOpen] = useState<{
    taskId: number;
    title: string;
    epicId?: string;
    readOnly?: boolean;
  } | null>(null);
  // A screen that hosts the log (RunLogHost) lets it outlive the card detail that holds this button.
  const openLog = useOpenRunLog();
  const done = task.taskStatus === 'done';
  const readable =
    projectId !== null &&
    task.draft === null &&
    task.assignee === 'ai' &&
    (done || task.taskStatus === 'todo' || task.taskStatus === 'doing');
  const awaitingDetail = seed === null;
  const hasTool = useAgentHasTool(
    readable && !done && !awaitingDetail ? projectId : null,
    readable && !done ? task.assignedAgent?.id : undefined,
    seed?.hasTool,
  );
  // The run and the epic's run are read at once with the agent's tools, not after them, so the button
  // settles after one round trip. A card with no agent shows no button, so it reads nothing.
  const readsEnabled = readable && !awaitingDetail && (done || task.assignedAgent !== undefined);
  const {
    run,
    status: runStatus,
    refresh,
  } = useBoardRun(projectId, task.id, readsEnabled, seed?.run);
  // A card of an open-ended epic (BUG, ENHANCEMENT) runs on its own, as a card outside an epic
  // does, even when its epic has run as a whole: the button and the log are the card's.
  const epicId = task.epic && !isOpenEndedEpic(task.epic.id) ? task.epic.id : null;
  const [epicRun, setEpicRun, epicStatus, epicAnswered] = useCardEpicRun(
    projectId,
    epicId,
    readsEnabled,
    seed?.epicRun,
  );
  const [starting, setStarting] = useState(false);
  const [startError, setStartError] = useState<string | null>(null);
  // Set before the first await, so a second press while the first is on its way starts nothing.
  const startingRef = useRef(false);
  if (!projectId || !readable || (!done && (!task.assignedAgent || hasTool === false))) {
    return null;
  }

  // The Button's own S size in both layouts; the width follows the label.
  const className = compact ? undefined : 'detail-btn';
  // A card of a planned epic that a person explicitly had run alone (`orchestrate run --force`)
  // keeps its own log, where that run is resumed; the epic's run is started from its other cards.
  const alone = epicId !== null && runStatus === 'ready' && run.forced === true;
  const hasEpicLog = epicId !== null && !alone && epicRun?.hasRun === true;
  const hasCardLog =
    (epicId === null || epicStatus !== 'loading') && runStatus === 'ready' && hasCardRun(run);
  // A done card shows only its execution log, and only when the card or its epic has a run.
  if (done && !hasEpicLog && !hasCardLog) return null;

  // Until what decides the button is read, a disabled placeholder holds its place and size.
  const placeholder = <RunLoadingButton className={className} />;
  if (!done && (hasTool === null || runStatus === 'loading' || epicStatus === 'loading')) {
    return placeholder;
  }

  // A card that waits for its turn still opens its log, where it can run out of order.
  const waiting = !done && task.waitingFor !== undefined;
  const active = !done && isRunActive(run.state);
  // A card of a never-run epic that the board runs alone (`mv <id> todo --force`) keeps its own log.
  const ownLog = alone || (active && epicId !== null && epicRun !== null && !epicRun.hasRun);
  // Any card of an epic that never ran starts the whole epic: the one way to start an epic's run.
  const runEpic =
    !done && epicId !== null && !ownLog && epicRun !== null && isCardOfIdleEpic(epicRun, task.id);
  // The seed can be a Detail read before the epic started, so the button that starts the epic waits
  // for the epic's own read: it never shows for a moment and then gives way to the log.
  if (runEpic && !epicAnswered) return placeholder;
  // A card outside an epic that never ran starts at once; one whose run was not read, or that has
  // a log, a session to resume, or a turn to wait for, opens its log instead.
  const runNow =
    !done && epicId === null && runStatus === 'ready' && !waiting && neverRan(run) && !active;
  const openLogOf = (taskId: number, title: string, logEpicId?: string) => {
    const target = { projectId, taskId, title, epicId: logEpicId, readOnly: done || undefined };
    if (openLog) openLog(target);
    else setLogOpen(target);
  };
  const startTask = async () => {
    if (startingRef.current) return;
    startingRef.current = true;
    setStarting(true);
    setStartError(null);
    let failure: string | null = null;
    try {
      failure = await startBoardRun(projectId, task.id);
    } finally {
      startingRef.current = false;
      setStarting(false);
    }
    if (failure !== null) {
      setStartError(failure || t('runLog.startFailed'));
      return;
    }
    void refresh();
    // The log shows the run as it goes, or as queued while every session of the agent is in use.
    openLogOf(task.id, task.title);
  };
  // The log of a card of an epic is the epic's: the run belongs to the epic. Only while the epic's
  // run could not be read (or on a done card whose own run exists without an epic run) does the
  // card open its own log, and so does a card run alone while its run is queued or running.
  const epicLog = done
    ? hasEpicLog
      ? epicId
      : undefined
    : epicId !== null && !ownLog && epicRun !== null
      ? epicId
      : undefined;
  const blocked = runEpic && cannotStart(epicRun);
  const note = done
    ? null
    : runEpic
      ? startError !== null
        ? startError || t('epic.runFailed')
        : runNote(epicRun, t)
      : runNow && startError !== null
        ? startError
        : run.agentLimit
          ? t('agentConnection.sessionLimitReached', { ...run.agentLimit })
          : runOutcomeNote(run, ja);
  const startEpic = async () => {
    if (!epicId || startingRef.current) return;
    startingRef.current = true;
    setStarting(true);
    setStartError(null);
    let result: Awaited<ReturnType<typeof startRun>>;
    try {
      result = await startRun(projectId, epicId);
    } finally {
      startingRef.current = false;
      setStarting(false);
    }
    if ('error' in result) {
      setStartError(result.error);
      return;
    }
    setEpicRun(result.run);
    if (result.run.hasRun) openLogOf(task.id, task.epic?.name ?? epicId, epicId);
  };

  return (
    <>
      {runEpic ? (
        <Button
          type="button"
          size="s"
          className={className}
          data-epic-run="idle"
          title={note ?? undefined}
          busy={starting}
          disabled={disabled || blocked}
          onPointerDown={(event) => event.stopPropagation()}
          onClick={() => void startEpic()}
        >
          {starting ? <SpinnerIcon size="inherit" /> : <PlayIcon aria-hidden="true" />}
          {t('epic.runEpic')}
        </Button>
      ) : runNow ? (
        <Button
          type="button"
          size="s"
          className={className}
          data-run-now=""
          title={note ?? undefined}
          busy={starting}
          disabled={disabled}
          onPointerDown={(event) => event.stopPropagation()}
          onClick={() => void startTask()}
        >
          {starting ? <SpinnerIcon size="inherit" /> : <PlayIcon aria-hidden="true" />}
          {t('runLog.runNow')}
        </Button>
      ) : (
        <Button
          type="button"
          size="s"
          variant="outline"
          // The one label in every state, so the button never jumps; the log below starts the run.
          className={className}
          data-run-state={active ? run.state : undefined}
          title={
            waiting
              ? `${t('order.waiting')}: ${t('order.after', { id: task.waitingFor })}`
              : (note ?? undefined)
          }
          disabled={disabled}
          onPointerDown={(event) => event.stopPropagation()}
          onClick={() =>
            epicLog === undefined
              ? openLogOf(task.id, task.title)
              : openLogOf(task.id, task.epic?.name ?? epicLog, epicLog)
          }
        >
          {!done && run.state === 'running' ? (
            <SpinnerIcon size="inherit" />
          ) : active ? (
            <LoaderIcon aria-hidden="true" />
          ) : (
            <ScrollTextIcon aria-hidden="true" />
          )}
          {ja ? '実行ログ' : 'Execution log'}
        </Button>
      )}
      {logOpen?.epicId !== undefined ? (
        <EpicRunLog
          kind={compact ? 'sheet' : 'dialog'}
          projectId={projectId}
          epicId={logOpen.epicId}
          title={logOpen.title}
          readOnly={logOpen.readOnly}
          onClose={() => {
            setLogOpen(null);
            void refresh();
          }}
        />
      ) : logOpen ? (
        <RunTaskLog
          kind={compact ? 'sheet' : 'dialog'}
          projectId={projectId}
          taskId={logOpen.taskId}
          title={logOpen.title}
          readOnly={logOpen.readOnly}
          onClose={() => {
            setLogOpen(null);
            void refresh();
          }}
        />
      ) : null}
      {(runNow || runEpic) && startError !== null ? (
        // Why the start failed, on the phone too, where the header has no room for other notes.
        <span
          role="alert"
          className="task-agent-run__note task-agent-run__error text-xs text-destructive"
        >
          {note}
        </span>
      ) : note && !compact ? (
        <span
          role="status"
          className="task-agent-run__note text-xs text-[var(--muted-foreground,inherit)]"
        >
          {note}
        </span>
      ) : null}
    </>
  );
}
