import { useCallback, useEffect, useState } from 'react';
import { loadAgents } from '../../shared/model/agents';
import { type EpicRun, fetchRun, toEpicRun } from './epicRun';
import type { DetailRunWire } from '../../shared/data/api/contracts';
import type { SectionSnapshot } from '../../shared/data/core/types';
import { type BoardRun, NO_RUN, fetchBoardRun, isRunActive, toBoardRun } from './runApi';

/**
 * What the card's Detail carries for the run button, so the button needs no reads of its own to
 * first appear. `hasTool` is whether the card's agent has a tool, `run` the card's run, and
 * `epicRun` the run of its epic (`null` for a card outside an epic).
 */
export interface RunSeed {
  hasTool: boolean;
  run: BoardRun;
  epicRun: EpicRun | null;
}

/** The seed a Detail's `run` event makes. */
export function runSeedOf(wire: DetailRunWire): RunSeed {
  return {
    hasTool: wire.hasTool,
    run: toBoardRun(wire.run as Partial<BoardRun>),
    epicRun: wire.epicRun ? toEpicRun(wire.epicRun as Partial<EpicRun>) : null,
  };
}

/**
 * The seed of a card's `document` section: the one its Detail carries, `null` while the Detail
 * has not answered yet (the button waits for it), or `undefined` when the Detail answered without
 * one or failed (the button reads what it needs itself).
 */
export function runSeedFrom(document: SectionSnapshot<'document'>): RunSeed | null | undefined {
  const wire = (document.data ?? document.partial)?.run;
  if (wire) return runSeedOf(wire);
  return document.state === 'absent' || document.state === 'loading' ? null : undefined;
}

/**
 * Whether the task's agent has a tool, which is what runs the task. `null` while the agents
 * load (the button shows Loading), and `false` when they fail to load (the button is hidden).
 */
export function useAgentHasTool(
  projectId: string | null,
  agentId: string | undefined,
  seed?: boolean,
) {
  const [hasTool, setHasTool] = useState<{ key: string; value: boolean } | null>(null);
  const key = `${projectId}:${agentId}`;
  const seeded = seed !== undefined;
  useEffect(() => {
    if (!projectId || !agentId || seeded) return;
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
  }, [key, projectId, agentId, seeded]);
  if (seed !== undefined && projectId && agentId) return seed;
  return hasTool?.key === key ? hasTool.value : null;
}

const POLL_MS = 3000;

/** Whether a read has answered: `loading` until the first answer, `failed` when it was unreadable. */
export type ReadStatus = 'loading' | 'ready' | 'failed';

/**
 * The latest run started from the board for the task, refreshed while it is queued or running.
 * `status` tells a run not read yet, or unreadable, from a card that never ran.
 */
export function useBoardRun(
  projectId: string | null,
  taskId: number,
  enabled: boolean,
  seed?: BoardRun,
) {
  const key = `${projectId}:${taskId}`;
  const [read, setRead] = useState<{ key: string; run: BoardRun; status: ReadStatus } | null>(null);
  // A read that has answered is newer than the seed; until then the seed stands in for it.
  const current =
    read?.key === key ? read : seed ? { key, run: seed, status: 'ready' as ReadStatus } : null;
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
  // A seed can come from a Detail read earlier (a card that ran since), so the run is read again
  // in the background; the seed holds the button's place until that answer comes.
  useEffect(() => {
    if (enabled) void refresh();
  }, [enabled, refresh]);
  const active = isRunActive(run.state);
  useEffect(() => {
    if (!enabled || !active) return;
    const timer = setInterval(() => void refresh(), POLL_MS);
    return () => clearInterval(timer);
  }, [enabled, active, refresh]);
  return { run, status, refresh };
}

/**
 * The run of the card's epic, read once; `null` for a card outside an epic or until it loads.
 * `status` is `ready` at once for a card outside an epic. `answered` says the run shown is this
 * read's (or a start's) answer, not the seed, which may be from a Detail read earlier.
 */
export function useCardEpicRun(
  projectId: string | null,
  epicId: string | null,
  enabled: boolean,
  seed?: EpicRun | null,
) {
  const [epicRun, setEpicRun] = useState<{ key: string; run: EpicRun | null } | null>(null);
  const key = `${projectId}:${epicId}`;
  const seeded = seed !== undefined && seed !== null;
  // Read again in the background even when seeded: the seed may be from an earlier Detail read.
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
  const answered = epicRun?.key === key;
  const current = answered ? epicRun : seeded ? { key, run: seed } : null;
  const status: ReadStatus =
    epicId === null ? 'ready' : current === null ? 'loading' : current.run ? 'ready' : 'failed';
  return [current?.run ?? null, set, status, answered] as const;
}
