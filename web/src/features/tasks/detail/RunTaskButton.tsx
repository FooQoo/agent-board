import { LoaderIcon, PlayIcon, ScrollTextIcon } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import type { TaskSummary } from '../../../shared/api/contracts';
import { loadAgents } from '../../../shared/api/agents';
import {
  type EpicRun,
  cannotStart,
  fetchRun,
  runNote,
  startRun,
} from '../../../shared/api/epicRun';
import { EpicRunLog } from '../../epics/run/EpicRunLog';
import { useOpenRunLog } from './RunLogHost';
import { RunTaskLog } from './RunTaskLog';
import { type BoardRun, NO_RUN, fetchBoardRun } from './runApi';

export type { BoardRun } from './runApi';

/**
 * Whether the task's agent has a tool, which is what runs the task. `null` while the agents
 * load, and `false` when they fail to load, so the button stays hidden in both cases.
 */
function useAgentHasTool(projectId: string | null, agentId: string | undefined) {
  const [hasTool, setHasTool] = useState<{ key: string; value: boolean } | null>(null);
  const key = `${projectId}:${agentId}`;
  useEffect(() => {
    if (!projectId || !agentId) return;
    let active = true;
    void loadAgents(projectId).then(
      (agents) => {
        if (active) {
          setHasTool({ key, value: agents.some((a) => a.id === agentId && a.tool !== null) });
        }
      },
      () => {
        if (active) setHasTool({ key, value: false });
      },
    );
    return () => {
      active = false;
    };
  }, [key, projectId, agentId]);
  return hasTool?.key === key ? hasTool.value : null;
}

const POLL_MS = 3000;

/** The latest run started from the board for the task, refreshed while it is queued or running. */
function useBoardRun(projectId: string | null, taskId: number, enabled: boolean) {
  const [run, setRun] = useState<BoardRun>(NO_RUN);
  const refresh = useCallback(async () => {
    if (!projectId) return;
    try {
      const next = await fetchBoardRun(projectId, taskId);
      if (next) setRun(next);
    } catch {
      // Keep the last known state; the next poll retries.
    }
  }, [projectId, taskId]);
  useEffect(() => {
    if (enabled) void refresh();
  }, [enabled, refresh]);
  const active = run.state === 'queued' || run.state === 'running';
  useEffect(() => {
    if (!enabled || !active) return;
    const timer = setInterval(() => void refresh(), POLL_MS);
    return () => clearInterval(timer);
  }, [enabled, active, refresh]);
  return { run, refresh };
}

/** The run of the card's epic, read once; `null` for a card outside an epic or until it loads. */
function useCardEpicRun(projectId: string | null, epicId: string | null, enabled: boolean) {
  const [epicRun, setEpicRun] = useState<{ key: string; run: EpicRun } | null>(null);
  const key = `${projectId}:${epicId}`;
  useEffect(() => {
    if (!enabled || !projectId || !epicId) return;
    let active = true;
    void fetchRun(projectId, epicId).then((result) => {
      if (active && 'run' in result) setEpicRun({ key, run: result.run });
    });
    return () => {
      active = false;
    };
  }, [enabled, key, projectId, epicId]);
  const set = useCallback((run: EpicRun) => setEpicRun({ key, run }), [key]);
  return [epicRun?.key === key ? epicRun.run : null, set] as const;
}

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
  const { run, refresh } = useBoardRun(projectId, task.id, hasTool === true);
  const epicId = task.epic?.id ?? null;
  const [epicRun, setEpicRun] = useCardEpicRun(projectId, epicId, hasTool === true);
  const [starting, setStarting] = useState(false);
  const [startError, setStartError] = useState<string | null>(null);
  if (
    !projectId ||
    hasTool !== true ||
    task.draft !== null ||
    task.assignee !== 'ai' ||
    (task.taskStatus !== 'todo' && task.taskStatus !== 'doing')
  ) {
    return null;
  }

  // A card that waits for its turn still opens its log, where it can run out of order.
  const waiting = task.waitingFor !== undefined;
  const active = run.state === 'queued' || run.state === 'running';
  const state = run.state === 'queued' || run.state === 'running' ? run.state : null;
  const className = compact
    ? 'h-6 w-[6.5rem] gap-1 px-2 text-[11px] [&_svg]:size-3'
    : 'detail-btn w-[8.5rem]';
  const openLogOf = (taskId: number, title: string, logEpicId?: string) => {
    if (openLog) openLog({ projectId, taskId, title, epicId: logEpicId });
    else setLogOpen({ taskId, title, epicId: logEpicId });
  };
  // The log of a card of an epic that has run is the epic's: the run belongs to the epic.
  const epicLog = epicId !== null && epicRun?.hasRun === true ? epicId : undefined;

  // Any card of an epic that never ran starts the whole epic: the one way to start an epic's run.
  const runEpic = epicId !== null && epicRun !== null && isCardOfIdleEpic(epicRun, task.id);
  const blocked = runEpic && cannotStart(epicRun);
  const note = runEpic
    ? startError !== null
      ? startError || t('epic.runFailed')
      : runNote(epicRun, t)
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
      {note && !compact ? (
        <span role="status" className="text-xs text-[var(--muted-foreground,inherit)]">
          {note}
        </span>
      ) : null}
    </>
  );
}
