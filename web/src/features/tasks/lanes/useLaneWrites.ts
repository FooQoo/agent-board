import { useCallback, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ColumnName, ProjectId } from '../../../shared/model/types';
import { moveFailureNotice } from '../api/lifecycle';
import { useArchiveSelected } from '../archive/useArchiveSelected';
import { useLaneMove } from '../useLaneMove';
import { useWrite } from '../../../shared/data/react/use-write';
import type { LaneCard } from './select';
import type { useLaneOverlay } from './useLaneOverlay';

/** The saves the lanes ask for; the screen's own routes (`MonitorWrites`) carry more and fit this. */
export interface LaneWrites {
  move(
    projectId: ProjectId,
    taskId: number,
    target: ColumnName,
    fromStatus: ColumnName,
  ): Promise<unknown>;
  archive(projectId: ProjectId, taskId: number): Promise<unknown>;
  archiveDone(projectId: ProjectId, ids: readonly number[]): Promise<unknown>;
}

/**
 * What the lanes of the phone write: a move at once, an archive of one card, and the archive of the
 * Done cards a person picked. A move stays on top of the lanes while its save is in flight and until a newer read
 * shows the project, and an archive until a read shows the card gone. A refused move says so in a notice.
 */
export function useLaneWrites({
  writes,
  projectId,
  overlay,
  closePending,
  onWritten,
}: {
  writes: LaneWrites | undefined;
  projectId: string;
  overlay: ReturnType<typeof useLaneOverlay>;
  closePending: () => void;
  onWritten?: () => void;
}) {
  const { t } = useTranslation();
  const [notice, setNotice] = useState<string | null>(null);
  const dismissNotice = useCallback(() => setNotice(null), []);
  // A move by a person is made at once, with no dialog: the card shows in its new lane before the
  // server answers, and a refusal takes it back. A task that moved meanwhile is not moved.
  const move = useLaneMove({
    write: async (id, target, from) => {
      if (writes) await writes.move(projectId as ProjectId, id, target, from);
    },
    apply: overlay.move,
    settle: overlay.settle,
    revert: overlay.unmove,
    onDone: () => onWritten?.(),
    notify: setNotice,
    refusal: (cause) => moveFailureNotice(cause, t),
  });
  const moveNow = async (item: LaneCard, target: ColumnName) => {
    if (!writes) return;
    await move(item.task.id, item.task.taskStatus, target);
  };
  const archive = useWrite<unknown, number>({
    mutationKey: ['phone-archive'],
    mutationFn: (id) => (writes ? writes.archive(projectId as ProjectId, id) : Promise.resolve()),
    onSuccess: (_result, id) => {
      overlay.hide([id]);
      closePending();
      onWritten?.();
    },
  });
  const archiveOne = async (item: LaneCard) => {
    try {
      await archive.mutateAsync(item.task.id);
      return true;
    } catch {
      return false;
    }
  };
  // The picked Done cards are archived in one save; the project is read again whether or not it went through.
  const archiveSelected = useArchiveSelected({
    write: async (ids) => {
      if (!writes) return;
      await writes.archiveDone(projectId as ProjectId, ids);
      overlay.hide(ids);
    },
    onSettled: onWritten,
  });
  return { moveNow, archiveOne, archiveSelected, notice, dismissNotice };
}
