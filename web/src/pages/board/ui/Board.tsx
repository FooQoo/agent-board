import { type ReactNode, useCallback, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ChevronLeftIcon, ChevronRightIcon } from 'lucide-react';
import { Button } from '@/shared/ui/button';
import { useLaneOverflow } from '../model/useLaneOverflow';
import { useLaneSelection } from '../../../features/backlog/useSelection';
import { groupTasks } from '../../../features/tasks/model/board';
import type { TaskSummary, ColumnName } from '../../../shared/api/contracts';
import type { BacklogTarget } from '../../../features/backlog/send';
import { BoardMessage, type BoardMessageKind } from './BoardMessage';
import { Lane, type LaneProps } from './Lane';
import { DragDropProvider } from '@dnd-kit/react';
import { dropPlacement } from '../../../shared/lib/gesture/sortableDrag';
import type { ProjectId } from '../../../shared/api/contracts';

const COLUMNS: ColumnName[] = ['backlog', 'todo', 'doing', 'done'];

function isColumn(value: unknown): value is ColumnName {
  return COLUMNS.includes(value as ColumnName);
}

export interface BoardProps {
  /** A state shown in place of the lanes; `null` shows the lanes. */
  message: Exclude<BoardMessageKind, 'empty'> | null;
  tasks: TaskSummary[];
  selectedId: number | null;
  onSelect: (id: number) => void;
  onRetry: () => void;
  onMove: (task: TaskSummary, column: ColumnName) => void;
  /** A card was dropped in another place of its own lane: just before `beforeId`, or at the end. */
  onReorder?: (task: TaskSummary, beforeId: number | null) => void;
  /** The picked Done cards were archived by the button of the selection bar. Resolves with whether every card was archived, which ends the selection mode. */
  onArchiveSelected?: (ids: number[]) => Promise<boolean>;
  archiveBusy?: boolean;
  /**
   * Cards of the Backlog were sent to Todo: by the button of the selection bar, or by dropping
   * them on the Todo lane. A drop on Doing or Done moves them there (`to`). The screen confirms a warning and shows the result. Returns whether the
   * send was started without a confirmation, which ends the selection mode.
   */
  onSend?: (ids: number[], to: BacklogTarget) => boolean;
  /** One unselected Backlog card dropped on another lane: a normal move, not the batch send. */
  onMoveBacklog?: (id: number, to: BacklogTarget) => void;
  sendBusy?: boolean;
  /** The EPIC-ID label of a card was pressed. */
  onOpenEpic?: (epicId: string) => void;
  projectId?: ProjectId;
  onAnswer?: (taskId: number) => void;
  layoutRef?: (node: HTMLDivElement | null) => void;
  /** The band of unanswered questions above the lanes. */
  band?: ReactNode;
  /** Draws the planned-version tag of a card. */
  renderVersion?: LaneProps['renderVersion'];
}

/**
 * The board of one project. The Backlog selection and the drag state belong to the project, so a
 * project change starts them over: a card of the same number in another project is not picked.
 */
export function Board(props: BoardProps) {
  return <ProjectBoard key={props.projectId ?? ''} {...props} />;
}

function ProjectBoard({
  message,
  tasks,
  selectedId,
  onSelect,
  onRetry,
  onMove,
  onReorder,
  onArchiveSelected,
  archiveBusy = false,
  onSend,
  onMoveBacklog,
  sendBusy = false,
  onOpenEpic,
  projectId,
  onAnswer,
  layoutRef,
  band,
  renderVersion,
}: BoardProps) {
  const { t } = useTranslation();
  const groups = groupTasks(tasks);
  const lanesArea = useLaneOverflow(message === null ? selectedId : null);
  const watchLanes = lanesArea.ref;
  const lanesRef = useCallback(
    (node: HTMLDivElement | null) => {
      layoutRef?.(node);
      watchLanes(node);
    },
    [layoutRef, watchLanes],
  );
  const { overflow } = lanesArea;
  const selection = useLaneSelection(groups.backlog.map((task) => task.id));
  // Entering the Done lane's selection picks every Done card; the person unpicks the ones to keep.
  const doneSelection = useLaneSelection(
    groups.done.map((task) => task.id),
    { preselect: true },
  );
  const [draggingId, setDraggingId] = useState<number | null>(null);
  // The lane under the pointer, also when the pointer is over one of its cards.
  const [overColumn, setOverColumn] = useState<string | null>(null);
  // A send that needs no confirmation ends the selection mode; a warning keeps it until answered.
  const send = (ids: number[], to: BacklogTarget = 'todo') => {
    if (onSend?.(ids, to)) selection.leave();
  };
  const archive = async (ids: number[]) => {
    if (await onArchiveSelected?.(ids)) doneSelection.leave();
  };
  if (message !== null) {
    return (
      <main className="board board--centered">
        <BoardMessage kind={message} onRetry={onRetry} />
      </main>
    );
  }

  // Reset the drag controller when cards change lanes so its retained source element cannot
  // remain beside the newly rendered card. Edits and same-lane reordering keep the controller.
  const draggingFromBacklog = groups.backlog.some((task) => task.id === draggingId);
  const laneMembership = tasks
    .map((task) => `${task.id}:${task.taskStatus}`)
    .sort()
    .join('|');
  // The band and the list it opens stay outside the keyed provider: a card changing lane resets the
  // drag controller, and must not close or reset a message list open above the board.
  return (
    <main className={band ? 'board board--with-band' : 'board'}>
      {band}
      <DragDropProvider
        key={laneMembership}
        onDragStart={(event) => {
          const id = event.operation.source?.data.taskId;
          setDraggingId(typeof id === 'number' ? id : null);
        }}
        onDragOver={(event) => {
          // Cards sort only inside their own lane. Another lane is a move, which waits for its reason, so
          // the card must not be shown there before it is confirmed.
          const { source, target } = event.operation;
          const group = dropPlacement(event.operation)?.group;
          setOverColumn(typeof group === 'string' ? group : null);
          if (source && target && source.data.column !== target.data.column) event.preventDefault();
        }}
        onDragEnd={(event) => {
          setDraggingId(null);
          setOverColumn(null);
          if (event.canceled) return;
          const taskId = event.operation.source?.data.taskId;
          const source = event.operation.source;
          const placement = dropPlacement(event.operation);
          const task = tasks.find((item) => item.id === taskId);
          const column = placement?.group;
          if (!task || !placement || !isColumn(column)) return;
          if (task.taskStatus === 'backlog' && column !== 'backlog' && onSend) {
            // The drag drops the focus from the card. The picked cards go to the lane as one batch send
            // when the grabbed one is among them; any other Backlog card is a normal move of its own.
            if (source?.element instanceof HTMLElement) source.element.focus();
            if (selection.selecting && selection.picked.includes(task.id))
              send(selection.picked, column);
            else if (onMoveBacklog) onMoveBacklog(task.id, column as BacklogTarget);
            else send([task.id], column);
            return;
          }
          if (task.taskStatus !== column) {
            // The drag drops the focus from the card. Give it back first, so the dialog returns to the card.
            if (source?.element instanceof HTMLElement) source.element.focus();
            onMove(task, column);
            return;
          }
          if (!onReorder || placement.unchanged || placement.index === null) return;
          const others = groups[column].filter((item) => item.id !== task.id);
          onReorder(task, others[placement.index]?.id ?? null);
        }}
      >
        <div
          className="board__lanes"
          ref={lanesRef}
          data-fit={lanesArea.fit}
          data-dragging={draggingId !== null ? 'true' : undefined}
          data-backlog-drag={draggingFromBacklog ? 'true' : undefined}
        >
          {COLUMNS.map((column) => (
            <Lane
              key={column}
              column={column}
              hovered={draggingFromBacklog && overColumn === column}
              tasks={groups[column]}
              selectedId={selectedId}
              onSelect={onSelect}
              onOpenEpic={onOpenEpic}
              projectId={projectId}
              onAnswer={onAnswer}
              renderVersion={renderVersion}
              picker={
                column === 'backlog' && onSend
                  ? {
                      action: 'send',
                      selection,
                      busy: sendBusy,
                      onSubmit: send,
                      draggingId,
                    }
                  : column === 'done' && onArchiveSelected
                    ? {
                        action: 'archive',
                        selection: doneSelection,
                        busy: archiveBusy,
                        onSubmit: archive,
                        draggingId: null,
                      }
                    : undefined
              }
            />
          ))}
        </div>
        {tasks.length === 0 && <BoardMessage kind="empty" />}
      </DragDropProvider>
      {/* Lanes scrolled out of view on a side: a shade along that edge and a button that brings the next lane in. */}
      {(['before', 'after'] as const).map((side) =>
        overflow[side] ? (
          <div
            key={side}
            className="board__lanes-cue"
            data-side={side}
            style={{ top: overflow.top, height: overflow.height }}
          >
            <Button
              type="button"
              size="s"
              variant="outline"
              iconOnly
              className="board__lanes-step"
              aria-label={t(side === 'before' ? 'board.lanesBefore' : 'board.lanesAfter')}
              title={t(side === 'before' ? 'board.lanesBefore' : 'board.lanesAfter')}
              onClick={() => lanesArea.step(side)}
            >
              {side === 'before' ? (
                <ChevronLeftIcon aria-hidden="true" />
              ) : (
                <ChevronRightIcon aria-hidden="true" />
              )}
            </Button>
          </div>
        ) : null,
      )}
    </main>
  );
}
