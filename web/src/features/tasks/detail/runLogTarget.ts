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
