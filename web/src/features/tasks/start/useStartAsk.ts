import { useCallback, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { loadAgents } from '../../../shared/api/agents';
import type { ProjectId, TaskSummary } from '../../../shared/api/contracts';
import { fetchBoardRun, startBoardRun } from '../detail/runApi';

/** What the question needs of a card; both the board's summary and the full task have it. */
export type StartCandidate = Pick<
  TaskSummary,
  'id' | 'title' | 'assignee' | 'assignedAgent' | 'draft'
>;

export interface StartAsk {
  /** The card the person is asked about, or `null`. */
  asking: StartCandidate | null;
  busy: boolean;
  /** Why the start was refused, or `null`. */
  notice: string | null;
  dismissNotice: () => void;
  /**
   * Asks whether to start the card's agent now, after a person moved the card to Todo or Doing.
   * Nothing is asked when the card is not runnable: not an AI card, a draft, an agent with no
   * tool, or work already queued or running.
   */
  offer: (taskId: number) => void;
  /** Starts the agent exactly as the Run button of the run log does. */
  yes: () => void;
  /** Closes the question; the move already happened and nothing starts. */
  no: () => void;
}

/**
 * Whether a person's move asks to start the agent: only a move that makes the card ready to run,
 * into Todo from Backlog or into Doing from Backlog, Todo, or Done. Moving a card back to Todo
 * (from Doing or Done) never asks.
 */
export function shouldOfferStart(from: string, to: string): boolean {
  if (to === 'todo') return from === 'backlog';
  if (to === 'doing') return from === 'backlog' || from === 'todo' || from === 'done';
  return false;
}

/**
 * The question that follows a person's move to Todo or Doing. A move never starts anything by
 * itself, so this only asks; Yes is the same start as the Run button of the run log (same request, same
 * refusals), and No or closing leaves the card as moved.
 */
export function useStartAsk(
  projectId: ProjectId | null,
  tasks: readonly StartCandidate[],
  onStarted: () => void,
): StartAsk {
  const { t } = useTranslation();
  const [pending, setPending] = useState<{ projectId: ProjectId; task: StartCandidate } | null>(
    null,
  );
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const tasksRef = useRef(tasks);
  tasksRef.current = tasks;
  const asking = pending !== null && pending.projectId === projectId ? pending.task : null;

  const offer = useCallback(
    (taskId: number) => {
      const task = tasksRef.current.find((item) => item.id === taskId);
      if (!projectId || !task || task.assignee !== 'ai' || task.draft !== null) return;
      const agentId = task.assignedAgent?.id;
      if (!agentId) return;
      void (async () => {
        try {
          const agents = await loadAgents(projectId);
          if (!agents.some((agent) => agent.id === agentId && agent.tool !== null)) return;
          const run = await fetchBoardRun(projectId, taskId);
          if (run === null || run.state === 'queued' || run.state === 'running') return;
          setPending({ projectId, task });
        } catch {
          // Without a clear answer the move stays a plain move.
        }
      })();
    },
    [projectId],
  );
  const no = useCallback(() => setPending(null), []);
  const yes = useCallback(() => {
    if (!pending || busy) return;
    setBusy(true);
    void startBoardRun(pending.projectId, pending.task.id).then((failure) => {
      setBusy(false);
      setPending(null);
      if (failure !== null) setNotice(failure || t('startAsk.failed'));
      onStarted();
    });
  }, [pending, busy, onStarted, t]);
  const dismissNotice = useCallback(() => setNotice(null), []);
  return { asking, busy, notice, dismissNotice, offer, yes, no };
}
