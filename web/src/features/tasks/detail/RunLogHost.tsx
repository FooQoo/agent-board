import { type ReactNode, createContext, useContext, useState } from 'react';
import { EpicRunLog } from '../../epics/run/EpicRunLog';
import { RunTaskLog } from './RunTaskLog';

interface LogTarget {
  projectId: string;
  taskId: number;
  title: string;
  /** The epic whose run the log is, when it is the epic's and not the card's. */
  epicId?: string;
}

const RunLogContext = createContext<((target: LogTarget) => void) | null>(null);

/** Opens the run log in the screen's host, when there is one; `null` where the button hosts it. */
export function useOpenRunLog() {
  return useContext(RunLogContext);
}

/**
 * Hosts the run log of a card for the screen around the card detail. The log opens from a button
 * inside the detail and the detail closes at the same time (`onOpen`), so the log cannot live in the
 * detail: it would go with it. Closing the log leaves the detail closed.
 */
export function RunLogHost({
  kind,
  onOpen,
  children,
}: {
  kind: 'dialog' | 'sheet';
  /** Closes the card detail. */
  onOpen: () => void;
  children: ReactNode;
}) {
  const [target, setTarget] = useState<LogTarget | null>(null);
  return (
    <RunLogContext.Provider
      value={(next) => {
        setTarget(next);
        onOpen();
      }}
    >
      {children}
      {target?.epicId !== undefined ? (
        <EpicRunLog
          kind={kind}
          projectId={target.projectId}
          epicId={target.epicId}
          title={target.title}
          onClose={() => setTarget(null)}
        />
      ) : target ? (
        <RunTaskLog
          kind={kind}
          projectId={target.projectId}
          taskId={target.taskId}
          title={target.title}
          onClose={() => setTarget(null)}
        />
      ) : null}
    </RunLogContext.Provider>
  );
}
