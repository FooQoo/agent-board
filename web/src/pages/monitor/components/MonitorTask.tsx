import { CardAgent } from '../../../shared/ui/agent/CardAgent';
import { useTranslation } from 'react-i18next';
import { cardStatusOf } from '../../../shared/model/cardStatus';
import { formatDateTime } from '../../../shared/lib/time/formatTime';
import { TaskCardContent, waitsOnQuestion } from '../../../features/tasks/card/TaskCard';
import { StatusLabel } from '../../../features/tasks/status/StatusLabel';
import { AcceptanceProgress } from '../../../features/tasks/acceptance/AcceptanceProgress';
import { DecisionAnswerButton } from '../../../features/messages/answer/DecisionAnswerButton';
import { AssigneeLabel } from '../../../features/tasks/assignee/AssigneeLabel';
import { EpicLabel } from '../../../features/epics/label/EpicLabel';
import { PlanTag } from '../../../features/versions/ui/PlanContext';
import type { MonitorTask as MonitorTaskModel, MonitorViewProps } from '../contracts';
import type { MonitorSection } from './MonitorSectionHeader';

export function MonitorTask({
  item,
  section,
  onOpenDetail,
  onOpenAnswer,
}: {
  item: MonitorTaskModel;
  section: MonitorSection;
  onOpenDetail?: MonitorViewProps['onOpenDetail'];
  /** The card's answer button was pressed; the sheet is drawn outside the cards. */
  onOpenAnswer?: (item: MonitorTaskModel) => void;
}) {
  const { t } = useTranslation();
  const task = item.task;
  const when =
    section === 'done'
      ? task.taskStatusChangedAt
      : section === 'todo'
        ? task.createdAt
        : task.agentStatusChangedAt;
  // The PC board and the phone share one rule for the state label (cardStatusOf).
  const status = cardStatusOf(task);
  const state = status.shows === 'lane' ? null : t(status.labelKey);
  const showsState = status.shows === 'run';
  const pending = status.shows === 'awaitingAnswer';
  const label = [
    `#${task.id}`,
    t(`column.${section}`),
    state ?? '',
    task.title,
    pending ? task.pendingReason : '',
  ]
    .filter(Boolean)
    .join(' ');
  return (
    <article
      className={`monitor-card monitor-card--${section}`}
      aria-label={label}
      aria-description={task.assignedAgent?.name}
      data-task-id={task.id}
      data-agent-status={showsState ? task.agentStatus : undefined}
      data-awaiting-answer={pending ? 'true' : undefined}
    >
      <span className="monitor-card__top">
        {/* The guide's sample cards have no number of their own; the span keeps the row's layout. */}
        <span className="monitor-card__id">{task.id > 0 ? `#${task.id}` : ''}</span>
        {task.assignedAgent ? (
          <CardAgent agent={task.assignedAgent} />
        ) : (
          <AssigneeLabel assignee={task.assignee} />
        )}
        <span className="monitor-card__indicators">
          {task.taskStatus === 'backlog' && (task.openQuestionIds?.length ?? 0) > 0 && (
            <span className="card__open-question">{t('backlog.openQuestion')}</span>
          )}
          {state !== null && <StatusLabel status={status} />}
          <AcceptanceProgress task={task} />
        </span>
      </span>
      <TaskCardContent
        task={task}
        showPendingReason={pending && !waitsOnQuestion(task)}
        titleClassName="monitor-card__title"
        reasonClassName="monitor-card__reason"
        titleActionDisabled={!onOpenDetail}
        onTitleClick={() => onOpenDetail?.(item, 'description')}
      >
        {task.epic && (
          <EpicLabel
            epic={task.epic}
            className="monitor-card__epic"
            disabled={!onOpenDetail}
            onClick={() => onOpenDetail?.(item, 'epic')}
          />
        )}
      </TaskCardContent>
      <span className="monitor-card__meta">
        <span className="monitor-card__plan">
          <PlanTag planned={task.plannedVersion ?? null} />
        </span>
        <span className="monitor-card__time">
          {when
            ? formatDateTime(when)
            : section === 'done'
              ? t('monitor.completedUnknown')
              : formatDateTime(task.agentStatusChangedAt)}
        </span>
      </span>
      {pending && waitsOnQuestion(task) && onOpenAnswer && (
        <div className="monitor-card__request">
          <DecisionAnswerButton taskId={task.id} onClick={() => onOpenAnswer(item)} />
        </div>
      )}
    </article>
  );
}
