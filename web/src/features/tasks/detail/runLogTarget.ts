export type LogTarget =
  | {
      kind?: 'task';
      projectId: string;
      taskId: number;
      title: string;
      /** The epic whose run the log is, when it is the epic's and not the card's. */
      epicId?: string;
    }
  | {
      kind: 'epic';
      projectId: string;
      epicId: string;
      title: string;
    }
  | {
      kind: 'request';
      projectId: string;
      requestId: string;
      title: string;
    };
