import { useCallback, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ProjectId } from '../../shared/model/types';
import { useWrite } from '../../shared/data/react/use-write';
import { movedMessage } from './epicSelection';
import { type BacklogTarget, type SendOutcome, sendEpicTasks, sendTasks } from './send';

const KEY = ['backlog-send'] as const;

export interface BacklogSend {
  busy: boolean;
  /** The failure of the last send, as a sentence for a notice, or `null`. A send that went through has none. */
  notice: string | null;
  dismissNotice: () => void;
  /** What a send to Todo moved by epic, as a sentence for a success notice, or `null`. */
  movedNotice: string | null;
  dismissMovedNotice: () => void;
  /** Sends the cards; false when nothing was sent (no cards, or a send still running). */
  request: (ids: readonly number[], epicId?: string, to?: BacklogTarget) => boolean;
}

/**
 * The send of Backlog cards, shared by the PC board and the phone: to Todo, or on the PC board to
 * Doing or Done. Only a failure or a partial send shows a notice, because the cards moving is the
 * answer.
 */
export function useBacklogSend(projectId: ProjectId | null, onSent: () => void): BacklogSend {
  const { t } = useTranslation();
  const [notice, setNotice] = useState<string | null>(null);
  const dismissNotice = useCallback(() => setNotice(null), []);
  const [movedNotice, setMovedNotice] = useState<string | null>(null);
  const dismissMovedNotice = useCallback(() => setMovedNotice(null), []);

  interface Send {
    ids: readonly number[];
    epicId?: string;
    to: BacklogTarget;
  }
  const send = useWrite<SendOutcome, Send>({
    mutationKey: KEY,
    mutationFn: ({ ids, epicId, to }) =>
      projectId === null
        ? Promise.resolve({ sent: [], failed: [] })
        : epicId
          ? sendEpicTasks(projectId, epicId, ids)
          : sendTasks(projectId, ids, to),
    onSuccess: ({ sent, failed, moved, refusal }, { ids, to }) => {
      if (moved) setMovedNotice(movedMessage(t, moved));
      const lane = t(`column.${to}`);
      const k = to === 'todo' ? 'backlog' : 'backlog.move';
      if (sent.length === 0 && refusal === 'acceptance_required')
        setNotice(t(`${k}.acceptanceRequired`, { lane }));
      else if (sent.length === 0) setNotice(t(`${k}.failed`, { lane }));
      else if (failed.length > 0)
        setNotice(
          t(`${k}.partial`, { sent: sent.length, total: ids.length, failed: failed.length }),
        );
      // A send that went through shows no notice: the cards moving is the answer.
    },
    onSettled: onSent,
  });
  const { mutateAsync, isWriting } = send;
  const run = useCallback(
    async (ids: readonly number[], epicId?: string, to: BacklogTarget = 'todo') => {
      if (projectId === null || isWriting() || ids.length === 0) return;
      await mutateAsync({ ids, epicId, to }).catch(() => {});
    },
    [projectId, isWriting, mutateAsync],
  );

  const request = useCallback(
    (ids: readonly number[], epicId?: string, to: BacklogTarget = 'todo') => {
      if (ids.length === 0 || isWriting()) return false;
      void run(ids, epicId, to);
      return true;
    },
    [run, isWriting],
  );
  return {
    busy: send.isPending,
    notice,
    dismissNotice,
    movedNotice,
    dismissMovedNotice,
    request,
  };
}
