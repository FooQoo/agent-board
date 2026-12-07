import { AcceptanceTabView } from '../../../features/tasks/detail/AcceptanceTabView';
import { HistoryTimeline } from '../../../features/tasks/history/HistoryTimeline';
import type { Problem } from '../../../shared/model/types';
import { resolveHistoryImage } from '../../../shared/model/messageAttachment';
import { useTaskDetail } from '../../../shared/data/react';
import { useWrite } from '../../../shared/data/react/use-write';
import { ResultsTab } from '../../../features/tasks/results/ResultsTab';
import type { MonitorReadResolvers, MonitorTask } from '../contracts';
import { attachmentResolver } from './attachment-resolver';
import { MonitorDocument } from './MonitorDocument';
import { MonitorSection } from './MonitorSection';

interface TabProps {
  item: MonitorTask;
}

/** The body tab. */
export function TaskBodyTab({
  item,
  resolvers,
  scrollParent,
  problems,
}: TabProps & {
  resolvers: MonitorReadResolvers;
  scrollParent: HTMLElement | null;
  problems: readonly Problem[];
}) {
  const detail = useTaskDetail(item.projectId, item.task.id);
  return (
    <MonitorSection snapshot={detail.document} onRetry={() => void detail.refresh()}>
      {(document, arriving) => (
        <MonitorDocument
          blocks={document.blocks}
          scrollParent={scrollParent}
          isStreaming={arriving}
          problems={problems}
          resolveAttachment={attachmentResolver((id) =>
            resolvers.attachmentUrl(item.projectId, item.task.id, id),
          )}
        />
      )}
    </MonitorSection>
  );
}

/**
 * The conditions tab: they come with the `document` section, which the body tab shares. The person can
 * check and uncheck them here, as on the board.
 */
export function TaskAcceptanceTab({
  item,
  resolvers,
}: TabProps & { resolvers: MonitorReadResolvers }) {
  const detail = useTaskDetail(item.projectId, item.task.id);
  const save = resolvers.setAcceptance;
  // A refusal rejects to the checkbox, which shows it; a save that went through reads the Detail again.
  const condition = useWrite<unknown, { conditionId: string; done: boolean }>({
    mutationFn: ({ conditionId, done }) =>
      save ? save(item.projectId, item.task.id, conditionId, done) : Promise.resolve(),
    onSuccess: () => void detail.refresh(),
  });
  const toggle = save
    ? (conditionId: string, done: boolean) => condition.mutateAsync({ conditionId, done })
    : undefined;
  return (
    <MonitorSection snapshot={detail.document} onRetry={() => void detail.refresh()}>
      {(document) => (
        <AcceptanceTabView
          task={{ acceptance: document.acceptance, acceptanceError: false }}
          onToggle={toggle}
          resolveAttachment={attachmentResolver((id) =>
            resolvers.attachmentUrl(item.projectId, item.task.id, id),
          )}
        />
      )}
    </MonitorSection>
  );
}

/** The history tab. */
export function TaskHistoryTab({
  item,
  resolvers,
}: TabProps & { resolvers: MonitorReadResolvers }) {
  const detail = useTaskDetail(item.projectId, item.task.id);
  return (
    <MonitorSection snapshot={detail.history} onRetry={() => void detail.refresh()}>
      {(history) => (
        <HistoryTimeline
          events={history.items}
          resolveAttachment={attachmentResolver((id) =>
            resolvers.attachmentUrl(item.projectId, item.task.id, id),
          )}
          resolveImage={(src) => resolveHistoryImage(item.projectId, src)}
        />
      )}
    </MonitorSection>
  );
}

/** The results tab: read from the results route while it is shown, and again when a history entry lands. */
export function TaskResultsTab({
  item,
  resolvers,
  active,
  focusVersion,
}: TabProps & {
  resolvers: MonitorReadResolvers;
  active: boolean;
  focusVersion?: number | null;
}) {
  const detail = useTaskDetail(item.projectId, item.task.id);
  return (
    <ResultsTab
      projectId={item.projectId}
      taskId={item.task.id}
      active={active}
      refreshKey={(detail.history.data ?? detail.history.partial)?.items.length}
      attachmentUrl={(id) => resolvers.attachmentUrl(item.projectId, item.task.id, id)}
      focusVersion={focusVersion}
    />
  );
}
