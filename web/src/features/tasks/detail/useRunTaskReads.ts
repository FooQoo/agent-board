import { useCallback, useEffect, useState } from 'react';
import { loadAgents } from '../../../shared/api/agents';
import { type EpicRun, fetchRun } from '../../../shared/api/epicRun';
import { type BoardRun, NO_RUN, fetchBoardRun } from './runApi';

/**
 * Whether the task's agent has a tool, which is what runs the task. `null` while the agents
 * load (the button shows Loading), and `false` when they fail to load (the button is hidden).
 */
export function useAgentHasTool(projectId: string | null, agentId: string | undefined) {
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

/** Whether a read has answered: `loading` until the first answer, `failed` when it was unreadable. */
export type ReadStatus = 'loading' | 'ready' | 'failed';

/**
 * The latest run started from the board for the task, refreshed while it is queued or running.
 * `status` tells a run not read yet, or unreadable, from a card that never ran.
 */
export function useBoardRun(projectId: string | null, taskId: number, enabled: boolean) {
  const key = `${projectId}:${taskId}`;
  const [read, setRead] = useState<{ key: string; run: BoardRun; status: ReadStatus } | null>(null);
  const current = read?.key === key ? read : null;
  const run = current?.run ?? NO_RUN;
  const status: ReadStatus = current?.status ?? 'loading';
  const refresh = useCallback(async () => {
    if (!projectId) return;
    let next: BoardRun | null = null;
    try {
      next = await fetchBoardRun(projectId, taskId);
    } catch {
      next = null;
    }
    // An unreadable answer keeps the last known run; the next poll retries.
    setRead((last) => {
      const known = last?.key === key ? last : null;
      if (next) return { key, run: next, status: 'ready' };
      return known?.status === 'ready' ? known : { key, run: NO_RUN, status: 'failed' };
    });
  }, [projectId, taskId, key]);
  useEffect(() => {
    if (enabled) void refresh();
  }, [enabled, refresh]);
  const active = run.state === 'queued' || run.state === 'running';
  useEffect(() => {
    if (!enabled || !active) return;
    const timer = setInterval(() => void refresh(), POLL_MS);
    return () => clearInterval(timer);
  }, [enabled, active, refresh]);
  return { run, status, refresh };
}

/**
 * The run of the card's epic, read once; `null` for a card outside an epic or until it loads.
 * `status` is `ready` at once for a card outside an epic.
 */
export function useCardEpicRun(projectId: string | null, epicId: string | null, enabled: boolean) {
  const [epicRun, setEpicRun] = useState<{ key: string; run: EpicRun | null } | null>(null);
  const key = `${projectId}:${epicId}`;
  useEffect(() => {
    if (!enabled || !projectId || !epicId) return;
    let active = true;
    void fetchRun(projectId, epicId).then(
      (result) => {
        if (active) setEpicRun({ key, run: 'run' in result ? result.run : null });
      },
      () => {
        if (active) setEpicRun({ key, run: null });
      },
    );
    return () => {
      active = false;
    };
  }, [enabled, key, projectId, epicId]);
  const set = useCallback((run: EpicRun) => setEpicRun({ key, run }), [key]);
  const current = epicRun?.key === key ? epicRun : null;
  const status: ReadStatus =
    epicId === null ? 'ready' : current === null ? 'loading' : current.run ? 'ready' : 'failed';
  return [current?.run ?? null, set, status] as const;
}
