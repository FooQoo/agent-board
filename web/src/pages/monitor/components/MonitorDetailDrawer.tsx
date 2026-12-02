import { useTranslation } from 'react-i18next';
import { TaskAgentRun } from '../../../features/tasks/detail/TaskAgentRun';
import { Drawer } from '../../../shared/ui/drawer';
import { AssigneeLabel } from '../../../features/tasks/assignee/AssigneeLabel';
import { stateLabel } from '../../../features/tasks/model/format';
import { StatusLabel } from '../../../features/tasks/status/StatusLabel';
import { MonitorDrawerPanels } from './MonitorDrawerPanels';
import type { Problem } from '../../../shared/api/contracts';
import type { MonitorTask, MonitorDetailTab, MonitorReadResolvers } from '../contracts';

export { shouldIgnoreTabSwipe } from '../hooks/useMonitorTabSwipe';

export function MonitorDetailDrawer({
  item,
  open,
  tab,
  onOpenChange,
  onSwitchClose,
  onTabChange,
  resolvers,
  problems = [],
  focusResultVersion = null,
}: {
  item: MonitorTask | null;
  open: boolean;
  tab: MonitorDetailTab;
  onOpenChange(open: boolean): void;
  /** Closes the drawer when replaced by another drawer, without reopening a previous list. */
  onSwitchClose?: () => void;
  onTabChange(tab: MonitorDetailTab): void;
  resolvers: MonitorReadResolvers;
  problems?: readonly (Problem & { projectId: string })[];
  focusResultVersion?: number | null;
}) {
  const { t } = useTranslation();
  if (!item) {
    // Mount the root closed so the first interaction also runs the enter transition.
    return (
      <Drawer open={false} onOpenChange={onOpenChange} identity="" title="">
        {null}
      </Drawer>
    );
  }

  const task = item.task;
  return (
    <Drawer
      className="monitor-detail-drawer"
      open={open}
      onOpenChange={onOpenChange}
      requestClose={
        onSwitchClose
          ? (after) => {
              onSwitchClose();
              after();
            }
          : undefined
      }
      identity={t('monitor.drawerIdentity', { id: task.id })}
      title={task.title}
      aside={
        <>
          {/* The PC drawer's status chips and assignee, in the phone sheet's first row. */}
          {stateLabel(task) !== null ? (
            <StatusLabel
              kind="agent"
              status={task.agentStatus}
              awaitingAnswer={task.awaitingAnswer}
              runState={task.runState}
              monitor
            />
          ) : (
            <StatusLabel kind="card" status={task.taskStatus} monitor />
          )}
          <AssigneeLabel assignee={task.assignee} />
        </>
      }
      label={
        // One head line holds the id, the chips and the icon; the assignee and the run button sit under
        // the title on the left, then the epic.
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 self-stretch">
          <TaskAgentRun projectId={item.projectId} task={task} compact />
          {task.epic && (
            <span className="mobile-drawer__epic-label" title={task.epic.name}>
              {task.epic.id}
            </span>
          )}
        </div>
      }
    >
      <MonitorDrawerPanels
        item={item}
        tab={tab}
        onTabChange={onTabChange}
        resolvers={resolvers}
        problems={problems}
        focusResultVersion={focusResultVersion}
      />
    </Drawer>
  );
}
