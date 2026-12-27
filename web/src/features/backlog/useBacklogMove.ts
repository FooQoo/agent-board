import { useCallback, useState } from 'react';
import { useWrite } from '../../shared/data/react/use-write';
import type { ProjectId } from '../../shared/model/types';
import { type BacklogTarget, sendTask } from './send';

/** What the screen shows for a single-card move: the same shape as `BacklogSend`, so one layer draws both. */
export interface BacklogMove {
  /** The reason a refused move gives, or `null`. A move that went through has no notice. */
  notice: string | null;
  dismissNotice: () => void;
  /** Moves one Backlog card. */
  request: (id: number, to?: BacklogTarget) => void;
}

/**
 * The move of one Backlog card to Todo, Doing or Done, as a person does it with a swipe tile, a plain
 * drag, or the send button of the details. It is a normal lane move: only that card moves, even when
 * it belongs to an epic; it is in the target lane at once (`apply`), the server is asked once for
 * that card, and a refusal puts the card back (`revert`) and says why in a notice. It never touches the selection mode or the batch send of picked cards
 * (`useBacklogSend`).
 */
export function useBacklogMove(
  projectId: ProjectId | null,
  {
    apply,
    settle,
    revert,
    onDone,
    refusal,
  }: {
    /** Shows the card in the target lane before the server has answered. */
    apply: (id: number, to: BacklogTarget) => void;
    /** The server accepted the move: the first newer read wins over the target lane. */
    settle: (id: number) => void;
    /** Takes the card back to the Backlog when the server refused. */
    revert: (id: number) => void;
    /** The move ended, in any way: the screen reads the project again. */
    onDone: () => void;
    /** The sentence for a notice when the server refused the move. */
    refusal: (cause: unknown) => string;
  },
): BacklogMove {
  const [notice, setNotice] = useState<string | null>(null);
  const dismissNotice = useCallback(() => setNotice(null), []);

  const mutation = useWrite<unknown, { id: number; to: BacklogTarget }>({
    mutationKey: ['backlog-move'],
    mutationFn: ({ id, to }) => sendTask(projectId as ProjectId, id, to),
    onMutate: ({ id, to }) => apply(id, to),
    onSuccess: (_result, { id }) => settle(id),
    onError: (cause, { id }) => {
      revert(id);
      setNotice(refusal(cause));
    },
    onSettled: onDone,
  });
  const { mutateAsync, isWriting } = mutation;
  const run = useCallback(
    async (id: number, to: BacklogTarget) => {
      // A second drop of a card still on its way would be refused, and its refusal would take
      // back the move that went through, so it is ignored, as on the other lanes.
      if (projectId === null || isWriting((move) => move.id === id)) return;
      await mutateAsync({ id, to }).catch(() => {});
    },
    [projectId, mutateAsync, isWriting],
  );

  const request = useCallback((id: number, to: BacklogTarget = 'todo') => void run(id, to), [run]);
  return { notice, dismissNotice, request };
}
