import {
  type ReactNode,
  Suspense,
  createContext,
  lazy,
  useCallback,
  useContext,
  useEffect,
  useState,
} from 'react';
import { switchModal } from '../../../shared/lib/modals/modalSwitch';
import { useExclusiveModal } from '../../../shared/lib/modals/useExclusiveModal';
import type { LogTarget } from './runLogTarget';

export type { LogTarget } from './runLogTarget';

const RunLogDialogs = lazy(() =>
  import('./RunLogDialogs').then((module) => ({ default: module.RunLogDialogs })),
);

const RunLogContext = createContext<((target: LogTarget) => void) | null>(null);

/** Opens the run log in the screen's host, when there is one; `null` where the button hosts it. */
export function useOpenRunLog() {
  return useContext(RunLogContext);
}

function targetKey(target: LogTarget): string {
  if (target.kind === 'request') return `request:${target.projectId}:${target.requestId}`;
  const mode = target.readOnly ? ':ro' : '';
  if (target.kind === 'epic') return `epic:${target.projectId}:${target.epicId}${mode}`;
  if (target.epicId !== undefined) return `epic:${target.projectId}:${target.epicId}${mode}`;
  return `task:${target.projectId}:${target.taskId}${mode}`;
}

/**
 * Claims the exclusive modal slot as soon as a run log is requested, even while its chunk loads,
 * and releases it when closed or replaced by another modal.
 */
function RunLogSlot({
  kind,
  target,
  onClose,
}: {
  kind: 'dialog' | 'sheet';
  target: LogTarget;
  onClose: () => void;
}) {
  useExclusiveModal(true, { onClose });
  return (
    <Suspense fallback={null}>
      <RunLogDialogs kind={kind} target={target} onClose={onClose} />
    </Suspense>
  );
}

/**
 * Hosts the run log of a card, an epic, or a request above the screens that open it. Opening a log
 * closes any open modal or drawer, so the log outlives the screen that opened it; closing the log
 * never reopens that screen. The PC card detail panel is not a modal, so it stays open behind the
 * log and is still there when the log closes.
 */
export function RunLogHost({
  kind,
  projectId,
  children,
}: {
  kind: 'dialog' | 'sheet';
  /** Closes an open run log when the active project changes. */
  projectId?: string | null;
  children: ReactNode;
}) {
  const parent = useOpenRunLog();
  const [target, setTarget] = useState<LogTarget | null>(null);

  useEffect(() => {
    if (projectId !== undefined) setTarget(null);
  }, [projectId]);

  const open = useCallback(
    (next: LogTarget) => {
      if (parent !== null) {
        parent(next);
        return;
      }
      switchModal(() => setTarget(next));
    },
    [parent],
  );

  const close = useCallback(() => setTarget(null), []);

  if (parent !== null) {
    return <RunLogContext.Provider value={open}>{children}</RunLogContext.Provider>;
  }

  return (
    <RunLogContext.Provider value={open}>
      {children}
      {target !== null ? (
        <RunLogSlot key={targetKey(target)} kind={kind} target={target} onClose={close} />
      ) : null}
    </RunLogContext.Provider>
  );
}
