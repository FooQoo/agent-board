import { useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import { TaskAgentRun } from '../../../features/tasks/detail/TaskAgentRun';
import { runSeedFrom } from '../../../features/tasks/detail/useRunTaskReads';
import { setTaskPlannedVersion, type VersionChoice } from '../../../features/versions/api/versions';
import { PlanTagPicker } from '../../../features/versions/ui/PlanTagPicker';
import { useDataCore, useTaskDetail } from '../../../shared/data/react';
import { Drawer } from '../../../shared/ui/drawer';
import { AssigneeLabel } from '../../../features/tasks/assignee/AssigneeLabel';
import { EpicLabel } from '../../../features/epics/label/EpicLabel';
import { stateLabel } from '../../../features/tasks/model/format';
import { StatusLabel } from '../../../features/tasks/status/StatusLabel';
import { MonitorDrawerPanels } from './MonitorDrawerPanels';
import type { Problem, ProjectId } from '../../../shared/api/contracts';
import type { MonitorTask, MonitorDetailTab, MonitorReadResolvers } from '../contracts';

/**
 * The card's planned version, changed from its tag. The Summary is read again after a save, or
 * after a refused one, so the card and the tag show what the server has. A running card holds its
 * plan, as the PC editor does.
 */
function MonitorPlan({ projectId, task }: { projectId: string; task: MonitorTask['task'] }) {
  const core = useDataCore();
  const save = useCallback(
    async (choice: VersionChoice, expected: string | null) => {
      try {
        await setTaskPlannedVersion(projectId as ProjectId, task.id, choice, expected);
      } finally {
        await core.refreshSummary(projectId as ProjectId);
      }
    },
    [core, projectId, task.id],
  );
  return (
    <PlanTagPicker
      planned={task.plannedVersion ?? null}
      disabled={task.agentStatus === 'running'}
      onSave={save}
    />
  );
}

/** The agent and run button of the drawer, fed by the card's Detail that the tabs read too. */
function MonitorAgentRun({ projectId, task }: { projectId: string; task: MonitorTask['task'] }) {
  const detail = useTaskDetail(projectId, task.id);
  return (
    <TaskAgentRun
      projectId={projectId}
      task={task}
      compact
      runSeed={runSeedFrom(detail.document)}
    />
  );
}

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
      identity={
        // The first row: the number, then the epic label, which opens the epic tab.
        <>
          <span>{t('monitor.drawerIdentity', { id: task.id })}</span>
          {task.epic && (
            // The sheet's top is a drag area: a press on the label is not a drag.
            <span
              className="monitor-detail-drawer__epic"
              onPointerDown={(event) => event.stopPropagation()}
            >
              <EpicLabel
                epic={task.epic}
                className="monitor-card__epic"
                onClick={() => onTabChange('epic')}
              />
            </span>
          )}
        </>
      }
      title={task.title}
      label={
        // Under the title: one state, then the assigned agent and the run button, or a person's icon.
        <div className="monitor-detail-drawer__meta">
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
          {task.assignee === 'human' ? (
            <AssigneeLabel assignee="human" />
          ) : (
            <MonitorAgentRun projectId={item.projectId} task={task} />
          )}
          <MonitorPlan projectId={item.projectId} task={task} />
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
