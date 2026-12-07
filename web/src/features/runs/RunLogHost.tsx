import { type ReactNode, Suspense, lazy, useCallback, useEffect, useState } from 'react';
import { switchModal } from '../../shared/lib/modals/modalSwitch';
import { useExclusiveModal } from '../../shared/lib/modals/useExclusiveModal';
import { type LogTarget, RunLogContext, useOpenRunLog } from '../../shared/lib/run-log/openRunLog';
import type { AwaitingAnswerHook } from './log/RequestRunLog';

const RunLogDialogs = lazy(() =>
  import('./RunLogDialogs').then((module) => ({ default: module.RunLogDialogs })),
);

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
  useAwaitingAnswer,
  onClose,
}: {
  kind: 'dialog' | 'sheet';
  target: LogTarget;
  useAwaitingAnswer?: AwaitingAnswerHook;
  onClose: () => void;
}) {
  useExclusiveModal(true, { onClose });
  return (
    <Suspense fallback={null}>
      <RunLogDialogs
        kind={kind}
        target={target}
        useAwaitingAnswer={useAwaitingAnswer}
        onClose={onClose}
      />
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
  useAwaitingAnswer,
  children,
}: {
  kind: 'dialog' | 'sheet';
  /** Closes an open run log when the active project changes. */
  projectId?: string | null;
  /** Tells whether a request's plan waits for the answer to a question it left (see `RequestRunLog`). */
  useAwaitingAnswer?: AwaitingAnswerHook;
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
        <RunLogSlot
          key={targetKey(target)}
          kind={kind}
          target={target}
          useAwaitingAnswer={useAwaitingAnswer}
          onClose={close}
        />
      ) : null}
    </RunLogContext.Provider>
  );
}
