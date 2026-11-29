import { useCallback, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useWrite } from '../../shared/data/react/use-write';
import type { ProjectId, TaskSummary } from '../../shared/api/contracts';
import { movedMessage, movingIds } from './epicSelection';
import { type BacklogTarget, movedOf, sendTask, withOpenQuestions } from './send';

/** What the screen shows for a single-card move: the same shape as `BacklogSend`, so one layer draws both. */
export interface BacklogMove {
  /** The card waiting for the person to confirm the warning about an open question, or `null`. */
  confirming: {
    ids: number[];
    warned: TaskSummary[];
    to: BacklogTarget;
  } | null;
  /** The confirmed move is running. A move with no warning shows no busy state: it is already on screen. */
  busy: boolean;
  /** The reason a refused move gives, or `null`. A move that went through has no notice. */
  notice: string | null;
  dismissNotice: () => void;
  /** What a move to Todo took along by epic, as a sentence for a success notice, or `null`. */
  movedNotice: string | null;
  dismissMovedNotice: () => void;
  /** Moves one Backlog card, or asks for the confirmation first when it has an open question. */
  request: (id: number, to?: BacklogTarget) => void;
  confirm: () => void;
  cancel: () => void;
}

/**
 * The move of one Backlog card to Todo, Doing or Done, as a person does it with a swipe tile, a plain
 * drag, or the send button of the details. It is a normal lane move: the card is in the target lane at
 * once (`apply`), the server is asked once for that card, and a refusal puts the card back (`revert`)
 * and says why in a notice. It never touches the selection mode or the batch send of picked cards
 * (`useBacklogSend`). The only extra step is the confirmation of an open question, which the rules
 * require.
 */
export function useBacklogMove(
  projectId: ProjectId | null,
  tasks: readonly TaskSummary[],
  {
    apply,
    settle,
    revert,
    onDone,
    refusal,
    onMoved,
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
    /** The server accepted the move, for a screen that follows it up (the start question). */
    onMoved?: (id: number, to: BacklogTarget) => void;
  },
): BacklogMove {
  const { t } = useTranslation();
  const [movedNotice, setMovedNotice] = useState<string | null>(null);
  const dismissMovedNotice = useCallback(() => setMovedNotice(null), []);
  const [pending, setPending] = useState<{
    projectId: ProjectId | null;
    value: NonNullable<BacklogMove['confirming']>;
  } | null>(null);
  // A pending confirmation belongs to the project that asked for it.
  const confirming = pending !== null && pending.projectId === projectId ? pending.value : null;
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const confirmed = useRef(false);
  const dismissNotice = useCallback(() => setNotice(null), []);

  // To Todo the rest of the card's epic moves with it, and the screen shows all of them at once.
  const cardsOf = useCallback(
    (id: number, to: BacklogTarget) =>
      to === 'todo'
        ? movingIds(
            tasks.filter((task) => task.taskStatus === 'backlog'),
            [id],
          )
        : [id],
    [tasks],
  );
  const mutation = useWrite<
    unknown,
    { id: number; ack: boolean; to: BacklogTarget; cards: number[] }
  >({
    mutationKey: ['backlog-move'],
    mutationFn: ({ id, ack, to }) => sendTask(projectId as ProjectId, id, ack, to),
    onMutate: ({ cards, to }) => {
      for (const card of cards) apply(card, to);
    },
    onSuccess: (result, { id, to, cards }) => {
      for (const card of cards) settle(card);
      const answer = result as { sent?: number[]; epics?: { epicId: string; count: number }[] };
      const moved =
        answer.sent && answer.epics ? movedOf({ sent: answer.sent, epics: answer.epics }) : null;
      if (to === 'todo' && moved) setMovedNotice(movedMessage(t, moved));
      onMoved?.(id, to);
    },
    onError: (cause, { cards }) => {
      for (const card of cards) revert(card);
      setNotice(refusal(cause));
    },
    onSettled: onDone,
  });
  const { mutateAsync } = mutation;
  const run = useCallback(
    async (id: number, ack: boolean, to: BacklogTarget) => {
      if (projectId === null) return;
      await mutateAsync({ id, ack, to, cards: cardsOf(id, to) }).catch(() => {});
    },
    [projectId, mutateAsync, cardsOf],
  );

  const request = useCallback(
    (id: number, to: BacklogTarget = 'todo') => {
      const warned = withOpenQuestions(tasks, cardsOf(id, to));
      if (warned.length > 0) {
        setPending({ projectId, value: { ids: [id], warned, to } });
        return;
      }
      void run(id, false, to);
    },
    [tasks, projectId, run, cardsOf],
  );
  const confirm = useCallback(() => {
    const id = confirming?.ids[0];
    if (!confirming || id === undefined || confirmed.current) return;
    confirmed.current = true;
    setBusy(true);
    void run(id, true, confirming.to).finally(() => {
      confirmed.current = false;
      setBusy(false);
      setPending(null);
    });
  }, [confirming, run]);
  const cancel = useCallback(() => setPending(null), []);
  return {
    confirming,
    busy,
    notice,
    dismissNotice,
    movedNotice,
    dismissMovedNotice,
    request,
    confirm,
    cancel,
  };
}
