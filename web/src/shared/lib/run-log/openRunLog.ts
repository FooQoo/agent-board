import { createContext, useContext } from 'react';

export type LogTarget =
  | {
      kind?: 'task';
      projectId: string;
      taskId: number;
      title: string;
      /** The epic whose run the log is, when it is the epic's and not the card's. */
      epicId?: string;
      /** Opened from a completed card: the log can be read, with no composer or run controls. */
      readOnly?: boolean;
    }
  | {
      kind: 'epic';
      projectId: string;
      epicId: string;
      title: string;
      /** Opened from a completed card: the log can be read, with no composer or run controls. */
      readOnly?: boolean;
    }
  | {
      kind: 'request';
      projectId: string;
      requestId: string;
      title: string;
    };

/** What the screen's run log host offers to open a log; `null` where there is no host. */
export const RunLogContext = createContext<((target: LogTarget) => void) | null>(null);

/** Opens the run log in the screen's host, when there is one; `null` where the button hosts it. */
export function useOpenRunLog() {
  return useContext(RunLogContext);
}
