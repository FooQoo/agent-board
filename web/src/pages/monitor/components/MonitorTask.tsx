import { CardAgent } from '../../../shared/ui/agent/CardAgent';
import { useTranslation } from 'react-i18next';
import { formatDateTime } from '../../../shared/lib/time/formatTime';
import { TaskCardContent, AcceptanceProgress, AssigneeLabel } from '@/features/tasks';
import { EpicLabel } from '@/features/epics';
import { PlanTag } from '@/features/versions';
import type { MonitorTask as MonitorTaskModel, MonitorViewProps } from '../contracts';
import type { MonitorSection } from './MonitorSectionHeader';

export function MonitorTask({
  item,
  section,
  onOpenDetail,
}: {
  item: MonitorTaskModel;
  section: MonitorSection;
  onOpenDetail?: MonitorViewProps['onOpenDetail'];
}) {
  const { t } = useTranslation();
  const task = item.task;
  const when = section === 'todo' ? task.createdAt : task.taskStatusChangedAt;
  const label = [`#${task.id}`, t(`column.${section}`), task.title].filter(Boolean).join(' ');
  return (
    <article
      className={`monitor-card monitor-card--${section}`}
      aria-label={label}
      aria-description={task.assignedAgent?.name}
      data-task-id={task.id}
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
          <AcceptanceProgress task={task} />
        </span>
      </span>
      <TaskCardContent
        task={task}
        titleClassName="monitor-card__title"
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
              : formatDateTime(task.taskStatusChangedAt)}
        </span>
      </span>
    </article>
  );
}
