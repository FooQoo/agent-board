import { useEffect, useReducer, useRef, useState } from 'react';
import type { ProjectId } from '../../../shared/api/contracts';
import { RunLogError, type SseFrame, readRunLog } from './runLogApi';
import {
  EMPTY_LOG,
  type LogEvent,
  type RunLogEnd,
  type RunLogState,
  type Snapshot,
  applyEnd,
  applyEvents,
  applySnapshot,
} from './runLogModel';

export type RunLogStatus = 'connecting' | 'open' | 'reconnecting' | 'ended' | 'error';

type Action =
  | { type: 'snapshot'; snapshot: Snapshot; resumed: boolean }
  | { type: 'events'; events: LogEvent[] }
  | { type: 'end'; end: RunLogEnd };

function reduce(state: RunLogState, action: Action): RunLogState {
  switch (action.type) {
    case 'snapshot':
      return applySnapshot(state, action.snapshot, action.resumed);
    case 'events':
      return applyEvents(state, action.events);
    case 'end':
      return applyEnd(state, action.end);
  }
}

const RETRY_MIN_MS = 1000;
const RETRY_MAX_MS = 5000;

function parse<T>(frame: SseFrame): T | null {
  try {
    return JSON.parse(frame.data) as T;
  } catch {
    return null;
  }
}

/**
 * Follows a card's run log: the snapshot, then each new event, until the run ends. A broken
 * connection is opened again after the last event held, so no event repeats or goes missing.
 * Nothing is read while `enabled` is false.
 */
export function useRunLog(
  projectId: ProjectId,
  taskId: number,
  options: { enabled?: boolean; workId?: number; followKey?: number } = {},
): { log: RunLogState; status: RunLogStatus; error: string | null } {
  const { enabled = true, workId, followKey = 0 } = options;
  const [log, dispatch] = useReducer(reduce, EMPTY_LOG);
  const [status, setStatus] = useState<RunLogStatus>('connecting');
  const [error, setError] = useState<string | null>(null);
  const nextSeq = useRef(0);
  nextSeq.current = log.nextSeq;

  // biome-ignore lint/correctness/useExhaustiveDependencies: `followKey` only makes the log connect again (a note resumed the card's session as a new run).
  useEffect(() => {
    if (!enabled) return;
    const abort = new AbortController();
    let delay = RETRY_MIN_MS;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let resumed = false;
    // Events that arrive between two frames are held and added in one step, so a burst draws once.
    let pending: LogEvent[] = [];
    let raf: number | undefined;
    const flush = () => {
      if (raf !== undefined) cancelAnimationFrame(raf);
      raf = undefined;
      if (pending.length === 0) return;
      const events = pending;
      pending = [];
      dispatch({ type: 'events', events });
    };
    const connect = async () => {
      let ended = false;
      try {
        await readRunLog(
          {
            projectId,
            taskId,
            workId,
            after: resumed && nextSeq.current > 0 ? nextSeq.current - 1 : undefined,
            signal: abort.signal,
          },
          (frame) => {
            delay = RETRY_MIN_MS;
            if (frame.event === 'snapshot') {
              flush();
              const snapshot = parse<Snapshot>(frame);
              if (snapshot) {
                dispatch({ type: 'snapshot', snapshot, resumed });
                // Events the snapshot carries are held now, even if the first connection is lost.
                nextSeq.current = resumed
                  ? Math.max(nextSeq.current, snapshot.nextSeq)
                  : snapshot.nextSeq;
                resumed = true;
                setStatus('open');
                setError(null);
              }
            } else if (frame.event === 'event') {
              const event = parse<LogEvent>(frame);
              if (event) {
                pending.push(event);
                raf ??= requestAnimationFrame(flush);
                nextSeq.current = Math.max(nextSeq.current, event.seq + 1);
              }
            } else if (frame.event === 'end') {
              flush();
              const end = parse<RunLogEnd>(frame) ?? { exitCode: null, endedAt: null };
              dispatch({ type: 'end', end });
              ended = true;
            }
          },
        );
      } catch (cause) {
        if (abort.signal.aborted) return;
        if (cause instanceof RunLogError && cause.final) {
          setError(cause.message);
          setStatus('error');
          return;
        }
      }
      flush();
      if (abort.signal.aborted) return;
      if (ended) {
        setStatus('ended');
        return;
      }
      // The stream closed without an end: ask again after the last event held.
      setStatus('reconnecting');
      timer = setTimeout(() => void connect(), delay);
      delay = Math.min(delay * 2, RETRY_MAX_MS);
    };
    setStatus('connecting');
    void connect();
    return () => {
      if (raf !== undefined) cancelAnimationFrame(raf);
      abort.abort();
      if (timer) clearTimeout(timer);
    };
  }, [enabled, projectId, taskId, workId, followKey]);

  return { log, status, error };
}
