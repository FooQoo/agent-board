import { CardAgent } from '../../../shared/ui/agent/CardAgent';
import { useTranslation } from 'react-i18next';
import type { ReactNode, RefCallback } from 'react';
import { stateLabel } from '../model/format';
import { formatDateTime } from '../../../shared/lib/time/formatTime';
import { AcceptanceProgress } from '../acceptance/AcceptanceProgress';
import type { EpicRef, TaskSummary as TaskModel } from '../../../shared/api/contracts';
import { GripVerticalIcon } from 'lucide-react';
import { AssigneeLabel } from '../assignee/AssigneeLabel';
import { StatusLabel } from '../status/StatusLabel';
import { WaitingBadge } from '../status/WaitingBadge';
import { useSortable } from '@dnd-kit/react/sortable';
import { DecisionAnswerButton } from '../answer/DecisionAnswerButton';
import type { ProjectId } from '../../../shared/api/contracts';
import { cardSensors } from '../../../shared/lib/gesture/sortableDrag';
import { Checkbox } from '@/shared/ui/checkbox';
import { RowButton } from '@/shared/ui/row-button';
import './card-answer.css';

export interface TaskCardProps {
  task: TaskModel;
  selected: boolean;
  onSelect: (id: number) => void;
  /** The card's place in its lane, in the order the board shows. */
  index?: number;
  /** Draws the card's EPIC-ID label. The page that composes the board supplies it; without it no label shows. */
  renderEpic?: (epic: EpicRef) => ReactNode;
  /** Draws the card's planned-version tag, in a slot of its own below the title. The board supplies it. */
  renderVersion?: (task: TaskModel) => ReactNode;
  projectId?: ProjectId;
  /** Opens the answer dialog at the card's first question; the dialog lives above the board. */
  onAnswer?: (taskId: number) => void;
  /** The selection mode of the Backlog lane: a circle at the left of the card. */
  selection?: CardSelection;
}

/** The circle that picks a card for the send to Todo, and the drag of the picked cards. */
export interface CardSelection {
  checked: boolean;
  onToggle: () => void;
  /** The card has no circle of its own (its epic is picked as a whole), but it is drawn picked and dragged with the rest. */
  noCheck?: boolean;
  /** The selected cards are being dragged: how many, on the card under the pointer; the others dim. */
  drag?: { count: number; lead: boolean };
}

export interface TaskCardViewProps {
  task: TaskModel;
  selected: boolean;
  isDragging?: boolean;
  onSelect: (id: number) => void;
  cardRef?: RefCallback<HTMLDivElement>;
  renderEpic?: (epic: EpicRef) => ReactNode;
  renderVersion?: (task: TaskModel) => ReactNode;
  showPendingReason?: boolean;
  selection?: CardSelection;
  children?: ReactNode;
}

export function TaskCardContent({
  task,
  titleClassName = 'card__title',
  reasonClassName = 'card__reason',
  showPendingReason = task.awaitingAnswer,
  titleActionDisabled,
  onTitleClick,
  children,
}: {
  task: TaskModel;
  titleClassName?: string;
  reasonClassName?: string;
  showPendingReason?: boolean;
  /** Optional title action for monitor detail navigation. */
  titleActionDisabled?: boolean;
  onTitleClick?: () => void;
  children?: ReactNode;
}) {
  return (
    <>
      {titleActionDisabled !== undefined ? (
        <RowButton
          type="button"
          className={titleClassName}
          disabled={titleActionDisabled}
          onClick={onTitleClick}
        >
          {task.title}
        </RowButton>
      ) : (
        <span className={titleClassName}>{task.title}</span>
      )}
      {task.waitingFor !== undefined && <WaitingBadge after={task.waitingFor} />}
      {children}
      {showPendingReason && <PendingReason task={task} className={reasonClassName} />}
    </>
  );
}

/**
 * Why a pending card waits: the number of its open questions, or the older single question's text
 * for a card that does not list them. A pending card with neither shows no reason.
 */
function PendingReason({ task, className }: { task: TaskModel; className: string }) {
  const { t } = useTranslation();
  const open = task.openQuestionIds?.length ?? 0;
  if (open > 0)
    return <span className={className}>{t('questions.card.waiting', { count: open })}</span>;
  if (task.pendingReason) return <span className={className}>{task.pendingReason}</span>;
  return null;
}

/** Whether a pending card offers the answer button: it waits on at least one open question. */
export function waitsOnQuestion(task: TaskModel): boolean {
  return (task.openQuestionIds?.length ?? 0) > 0 || task.pendingRequestId !== null;
}

/** Visual card shell, independent of drag-and-drop and inline answer controllers. */
export function TaskCardView({
  task,
  selected,
  isDragging = false,
  onSelect,
  cardRef,
  renderEpic,
  renderVersion,
  showPendingReason = task.awaitingAnswer,
  selection,
  children,
}: TaskCardViewProps) {
  const { t } = useTranslation();
  const showsState = stateLabel(task, t) !== null;
  const pending = showsState && task.awaitingAnswer;
  const className = [
    'card',
    pending ? 'card--pending' : '',
    task.waitingFor !== undefined ? 'card--waiting' : '',
    selected ? 'card--selected' : '',
    isDragging ? 'card--dragging' : '',
    selection?.checked ? 'card--picked' : '',
    selection?.drag && !selection.drag.lead ? 'card--group-drag' : '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <div
      className={
        selection && !selection.noCheck ? 'card__item card__item--selecting' : 'card__item'
      }
      role="group"
      aria-description={task.assignedAgent?.name}
      tabIndex={-1}
    >
      {selection && !selection.noCheck && (
        <Checkbox
          className="card__pick"
          checked={selection.checked}
          aria-label={t('backlog.selectCard', { id: task.id })}
          onCheckedChange={selection.onToggle}
        />
      )}
      <div
        ref={cardRef}
        className={className}
        role="button"
        tabIndex={0}
        aria-current={selected ? 'true' : 'false'}
        data-lane={task.taskStatus}
        data-drag-count={selection?.drag?.lead ? selection.drag.count : undefined}
        onClick={() => onSelect(task.id)}
        onKeyDown={(event) => {
          if (event.key === 'Enter' && event.target === event.currentTarget) onSelect(task.id);
        }}
      >
        <span className="card__top">
          <span className="card__grip" aria-hidden="true">
            <GripVerticalIcon focusable="false" className="grip" />
          </span>
          {/* The guide's sample cards have no number of their own. */}
          {task.id > 0 && <span className="card__id">#{task.id}</span>}
          {task.assignedAgent ? (
            <CardAgent agent={task.assignedAgent} />
          ) : (
            <AssigneeLabel assignee={task.assignee} />
          )}
          {task.draft !== null && <span className="card__draft">{t('draft.label')}</span>}
          {task.taskStatus === 'backlog' && (task.openQuestionIds?.length ?? 0) > 0 && (
            <span className="card__open-question">{t('backlog.openQuestion')}</span>
          )}
          {/* The chips follow the id on the same line and wrap left to right, by one rule at every width. */}
          <span className="card__side">
            {showsState && (
              <StatusLabel
                kind="agent"
                status={task.agentStatus}
                awaitingAnswer={task.awaitingAnswer}
                runState={task.runState}
              />
            )}
            <AcceptanceProgress task={task} />
          </span>
        </span>
        <TaskCardContent task={task} showPendingReason={pending && showPendingReason}>
          {task.epic && renderEpic?.(task.epic)}
        </TaskCardContent>
        <span className="card__foot">
          <span className="card__when">
            {renderVersion && (
              <span className="card__plan" data-slot="plan">
                {renderVersion(task)}
              </span>
            )}
            <span className="card__updated">{formatDateTime(task.updatedAt)}</span>
          </span>
        </span>
      </div>
      {children}
    </div>
  );
}

/**
 * A board card. It is a direct child of its lane's card container, so the sorting moves it among its
 * siblings and the lane keeps its gaps. The card is the draggable, selectable area (the drag library gives it the button role); the
 * EPIC-ID label is a button of its own, so a press on it opens the epic and does not select the card.
 */
export function TaskCard({
  task,
  selected,
  index = 0,
  onSelect,
  renderEpic,
  renderVersion,
  projectId,
  onAnswer,
  selection,
}: TaskCardProps) {
  const { t } = useTranslation();
  const showsState = stateLabel(task, t) !== null;
  const pending = showsState && task.awaitingAnswer;
  const showInlineAnswer = Boolean(projectId && onAnswer && pending && waitsOnQuestion(task));
  const { ref, isDragging } = useSortable({
    id: `card-${task.id}`,
    index,
    group: task.taskStatus,
    data: { taskId: task.id, column: task.taskStatus },
    sensors: cardSensors,
  });
  return (
    <TaskCardView
      task={task}
      selected={selected}
      isDragging={isDragging}
      onSelect={onSelect}
      cardRef={ref}
      renderEpic={renderEpic}
      renderVersion={renderVersion}
      showPendingReason
      selection={selection}
    >
      {projectId && onAnswer && showInlineAnswer && (
        <div className="card__answer">
          <DecisionAnswerButton taskId={task.id} onClick={() => onAnswer(task.id)} />
        </div>
      )}
    </TaskCardView>
  );
}
