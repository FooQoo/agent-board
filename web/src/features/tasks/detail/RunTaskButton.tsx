import { LoaderIcon, PlayIcon, ScrollTextIcon } from 'lucide-react';
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import type { TaskSummary } from '../../../shared/api/contracts';
import { type EpicRun, cannotStart, runNote, startRun } from '../../../shared/api/epicRun';
import { EpicRunLog } from '../runlog/EpicRunLog';
import { useOpenRunLog } from './RunLogHost';
import { RunTaskLog } from './RunTaskLog';
import { type BoardRun, neverRan, startBoardRun } from './runApi';
import { useAgentHasTool, useBoardRun, useCardEpicRun } from './useRunTaskReads';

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
}: {
  projectId: string | null;
  task: TaskSummary;
  disabled?: boolean;
  compact?: boolean;
}) {
  const { t, i18n } = useTranslation();
  const ja = i18n.language.startsWith('ja');
  const [logOpen, setLogOpen] = useState<{
    taskId: number;
    title: string;
    epicId?: string;
  } | null>(null);
  // A screen that hosts the log (RunLogHost) lets it outlive the card detail that holds this button.
  const openLog = useOpenRunLog();
  const hasTool = useAgentHasTool(projectId, task.assignedAgent?.id);
  const { run, status: runStatus, refresh } = useBoardRun(projectId, task.id, hasTool === true);
  const epicId = task.epic?.id ?? null;
  const [epicRun, setEpicRun, epicStatus] = useCardEpicRun(projectId, epicId, hasTool === true);
  const [starting, setStarting] = useState(false);
  const [startError, setStartError] = useState<string | null>(null);
  // Set before the first await, so a second press while the first is on its way starts nothing.
  const startingRef = useRef(false);
  if (
    !projectId ||
    !task.assignedAgent ||
    hasTool === false ||
    task.draft !== null ||
    task.assignee !== 'ai' ||
    (task.taskStatus !== 'todo' && task.taskStatus !== 'doing')
  ) {
    return null;
  }

  const className = compact
    ? 'h-6 w-[6.5rem] gap-1 px-2 text-[11px] [&_svg]:size-3'
    : 'detail-btn w-[8.5rem]';

  // Until what decides the button is read, a disabled placeholder holds its place and size, so the
  // header does not move when the button settles.
  if (hasTool === null || runStatus === 'loading' || epicStatus === 'loading') {
    return (
      <Button
        type="button"
        size="s"
        variant="outline"
        className={className}
        data-run-loading=""
        disabled
        onPointerDown={(event) => event.stopPropagation()}
      >
        <LoaderIcon aria-hidden="true" className="animate-spin motion-reduce:animate-none" />
        {t('runLog.loadingRun')}
      </Button>
    );
  }

  // A card that waits for its turn still opens its log, where it can run out of order.
  const waiting = task.waitingFor !== undefined;
  const active = run.state === 'queued' || run.state === 'running';
  const state = run.state === 'queued' || run.state === 'running' ? run.state : null;
  // A card outside an epic that never ran starts at once; one whose run was not read, or that has
  // a log, a session to resume, or a turn to wait for, opens its log instead.
  const runNow = epicId === null && runStatus === 'ready' && !waiting && neverRan(run) && !active;
  const openLogOf = (taskId: number, title: string, logEpicId?: string) => {
    if (openLog) openLog({ projectId, taskId, title, epicId: logEpicId });
    else setLogOpen({ taskId, title, epicId: logEpicId });
  };
  const startTask = async () => {
    if (startingRef.current) return;
    startingRef.current = true;
    setStarting(true);
    setStartError(null);
    const failure = await startBoardRun(projectId, task.id);
    startingRef.current = false;
    setStarting(false);
    if (failure !== null) {
      setStartError(failure || t('runLog.startFailed'));
      return;
    }
    void refresh();
    // The log shows the run as it goes, or as queued while every session of the agent is in use.
    openLogOf(task.id, task.title);
  };
  // The log of a card of an epic is the epic's: the run belongs to the epic. Only while the epic's
  // run could not be read does the card open its own log.
  const epicLog = epicId !== null && epicRun !== null ? epicId : undefined;

  // Any card of an epic that never ran starts the whole epic: the one way to start an epic's run.
  const runEpic = epicId !== null && epicRun !== null && isCardOfIdleEpic(epicRun, task.id);
  const blocked = runEpic && cannotStart(epicRun);
  const note = runEpic
    ? startError !== null
      ? startError || t('epic.runFailed')
      : runNote(epicRun, t)
    : runNow && startError !== null
      ? startError
      : run.agentLimit
        ? t('agentConnection.sessionLimitReached', { ...run.agentLimit })
        : runOutcomeNote(run, ja);
  const startEpic = async () => {
    if (!epicId) return;
    setStarting(true);
    setStartError(null);
    const result = await startRun(projectId, epicId);
    setStarting(false);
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
          // The same width as the log button, so the label change does not move it.
          className={className}
          data-epic-run="idle"
          title={note ?? undefined}
          disabled={disabled || starting || blocked}
          onPointerDown={(event) => event.stopPropagation()}
          onClick={() => void startEpic()}
        >
          {starting ? (
            <LoaderIcon aria-hidden="true" className="animate-spin motion-reduce:animate-none" />
          ) : (
            <PlayIcon aria-hidden="true" />
          )}
          {t('epic.runEpic')}
        </Button>
      ) : runNow ? (
        <Button
          type="button"
          size="s"
          // The same width as the log button, so the label change does not move it.
          className={className}
          data-run-now=""
          title={note ?? undefined}
          aria-busy={starting || undefined}
          disabled={disabled || starting}
          onPointerDown={(event) => event.stopPropagation()}
          onClick={() => void startTask()}
        >
          {starting ? (
            <LoaderIcon aria-hidden="true" className="animate-spin motion-reduce:animate-none" />
          ) : (
            <PlayIcon aria-hidden="true" />
          )}
          {t('runLog.runNow')}
        </Button>
      ) : (
        <Button
          type="button"
          size="s"
          variant="outline"
          // The one label in every state, so the button never jumps; the log below starts the run.
          className={className}
          data-run-state={state ?? undefined}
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
          {active ? (
            <LoaderIcon
              aria-hidden="true"
              className={run.state === 'running' ? 'animate-spin motion-reduce:animate-none' : ''}
            />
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
          onClose={() => {
            setLogOpen(null);
            void refresh();
          }}
        />
      ) : null}
      {runNow && startError !== null ? (
        // Why the start failed, on the phone too, where the header has no room for other notes.
        <span role="alert" className="task-agent-run__error text-xs text-destructive">
          {note}
        </span>
      ) : note && !compact ? (
        <span role="status" className="text-xs text-[var(--muted-foreground,inherit)]">
          {note}
        </span>
      ) : null}
    </>
  );
}
