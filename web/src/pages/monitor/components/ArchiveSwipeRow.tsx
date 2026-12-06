import { RotateCcwIcon } from 'lucide-react';
import { type KeyboardEvent, memo, useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { SwipeRow } from '@/shared/ui/swipe-row/SwipeRow';
import type { ArchivedTask } from '../../../features/tasks/api/read';
import type { ProjectId } from '../../../shared/api/contracts';
import type { MonitorTask as MonitorTaskModel } from '../contracts';
import { MonitorTask } from './MonitorTask';
import { formatDateTime } from '../../../shared/lib/time/formatTime';
import './monitor-lanes.css';

export interface ArchiveSwipeRowProps {
  task: ArchivedTask;
  projectId: ProjectId;
  projectName: string;
  /** The Restore tile is showing. */
  revealed: boolean;
  /** The row is being restored: the tile cannot be pressed twice. */
  busy: boolean;
  /** Both callbacks take the task id, so one stable function serves every row. */
  onRevealChange: (id: number, revealed: boolean) => void;
  onRestore: (id: number) => void;
  /** Set by the virtual list: where the row sits, and the ref that measures its height. */
  virtual?: {
    index: number;
    count: number;
    start: number;
    measureRef: (element: HTMLElement | null) => void;
  };
}

/**
 * One archived task, drawn with the card the lanes use. A swipe to the left uncovers the Restore
 * tile on the right at once, with no choosing first (nothing else in the drawer moves sideways). A tap on an
 * open row closes the tile; a tap on a closed one does nothing, since an archived task has no
 * detail to open. Under the card, the lane it returns to and the date it was archived.
 */
export const ArchiveSwipeRow = memo(function ArchiveSwipeRow({
  task,
  projectId,
  projectName,
  revealed,
  busy,
  onRevealChange,
  onRestore,
  virtual,
}: ArchiveSwipeRowProps) {
  const { t } = useTranslation();
  const ref = useRef<HTMLDivElement>(null);
  const restoreRef = useRef<HTMLButtonElement>(null);
  // A reveal asked for with the keyboard moves focus to Restore once its tile is on screen.
  const focusRestore = useRef(false);
  useEffect(() => {
    if (revealed && focusRestore.current) restoreRef.current?.focus();
    focusRestore.current = false;
  }, [revealed]);
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.target === ref.current && ['ArrowLeft', 'Enter', ' '].includes(event.key)) {
      event.preventDefault();
      focusRestore.current = true;
      onRevealChange(task.id, true);
    } else if (event.key === 'ArrowRight' && revealed) {
      // Escape is left to the drawer, which it closes.
      event.preventDefault();
      onRevealChange(task.id, false);
      ref.current?.focus();
    }
  };
  // The card never reads more than a list card shows; an archived task is one of those.
  const item = { projectId, projectName, task } as MonitorTaskModel;
  return (
    <div
      role="listitem"
      className={virtual ? 'archive-row archive-row--virtual' : 'archive-row'}
      data-archive-row={task.id}
      ref={virtual?.measureRef}
      data-index={virtual?.index}
      aria-setsize={virtual?.count}
      aria-posinset={virtual ? virtual.index + 1 : undefined}
      style={virtual ? { transform: `translateY(${virtual.start}px)` } : undefined}
    >
      <SwipeRow
        ref={ref}
        // A swipe to the left uncovers Restore at once, with no hold to choose the row first.
        right={[
          {
            id: 'restore',
            ref: restoreRef,
            label: t('archive.restoreTask', { id: task.id }),
            icon: <RotateCcwIcon aria-hidden="true" />,
            busy,
            onClick: () => onRestore(task.id),
          },
        ]}
        revealed={revealed ? 'right' : null}
        onRevealChange={(next) => onRevealChange(task.id, next === 'right')}
        disabled={busy}
        itemKey={task.id}
        rowProps={{
          // Without a finger the card is the way in: focus it, then Enter or the left arrow opens Restore.
          tabIndex: 0,
          role: 'group',
          'aria-label': `#${task.id} ${task.title}`,
          'aria-keyshortcuts': 'ArrowLeft Enter',
          onKeyDown,
        }}
      >
        <MonitorTask item={item} section={task.taskStatus} />
      </SwipeRow>
      <p className="archive-row__meta">
        <span>{t('archive.returnsTo', { lane: t(`monitor.status.${task.taskStatus}`) })}</span>
        <time dateTime={task.archivedAt ?? undefined}>
          {t('archive.archivedOn', {
            date: task.archivedAt ? formatDateTime(task.archivedAt) : '—',
          })}
        </time>
      </p>
    </div>
  );
});
