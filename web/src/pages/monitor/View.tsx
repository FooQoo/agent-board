import { Suspense, useEffect, useId, useMemo, useRef, useState } from 'react';
import { BacklogSendLayer } from '@/features/backlog';
import { TransientNotice } from '../../shared/ui/transient-notice/TransientNotice';
import { Header } from '../../shared/ui/app-header/Header';
import { savingSettingsSlot, sheetSettingsSlot } from '@/features/settings';
import type { MonitorViewProps } from './contracts';
import { LaneTabs } from './components/LaneTabs';
import { PhoneNav } from './components/PhoneNav';
import { MonitorLanes } from './components/MonitorLanes';
import {
  type LanePending,
  MonitorLaneDialogs,
  pendingNavItem,
} from './components/MonitorLaneDialogs';
import type { MonitorSection } from './components/MonitorSectionHeader';
import './components/monitor-lanes.css';
import { Freshness } from './components/Freshness';
import { useArchiveSheet } from './hooks/useArchiveSheet';
import { orderLanes, useLaneOverlay } from '@/features/tasks';
import { useMonitorDetailDrawer } from './hooks/useMonitorDetailDrawer';
import { useResultLinkDrawer } from './hooks/useResultLinkDrawer';
import { useReportOpen } from './hooks/useReportOpen';
import { PlanSheetHost } from '@/features/versions';
import { LampScreen } from '@/features/lamp';
import { useMonitorWrites } from './hooks/useMonitorWrites';
import { unconnectedMonitorReadResolvers } from './contracts';
import { preloadable } from '../../shared/lib/lazy/preloadable';

/** The drawer, with the Markdown view, history and swipe code, loads after the list is shown. */
const detailDrawer = preloadable(() =>
  import('./components/MonitorDetailDrawer').then((module) => module.MonitorDetailDrawer),
);

/** Fetches the drawer's code; the view calls it once the list is shown. */
export const preloadMonitorDrawer = detailDrawer.preload;

export function MonitorView(props: MonitorViewProps) {
  // Without an endpoint (the sample-data mode, the demo) the choices stay in this browser.
  const { preferences, settings: given } = props;
  const settings = useMemo(
    () => given ?? (preferences ? savingSettingsSlot(preferences, 'sheet') : sheetSettingsSlot),
    [given, preferences],
  );
  const lanesId = useId();
  const tabsRef = useRef<HTMLDivElement>(null);
  const [lane, setLane] = useState<MonitorSection>('doing'); // opens on Doing, whatever lanes come before it
  const [pending, setPending] = useState<LanePending>(null);
  // The Lamp item of the bar shows the Lamp screen in place of the lanes.
  const [lampOpen, setLampOpen] = useState(false);
  useEffect(() => {
    // A failed fetch is tried again when the drawer is first rendered.
    detailDrawer.preload().catch(() => {});
  }, []);
  const projectId = props.projectId ?? '';
  const { backlog, todo, doing, done, freshness } = props;
  // Kept between renders, so the lanes see a new order only when the project is read again.
  const read = useMemo(
    () => orderLanes({ backlog, todo, doing, done }),
    [backlog, todo, doing, done],
  );
  // What this phone saved stays on screen until a read shows it, so nothing jumps back and forth.
  const overlay = useLaneOverlay(read);
  const ordered = overlay.lanes;
  const tasks = [...ordered.backlog, ...ordered.todo, ...ordered.doing, ...ordered.done];
  const detail = useMonitorDetailDrawer(tasks);
  const { resultLink, onResultLinkClose } = props;
  useResultLinkDrawer(tasks, resultLink ?? null, detail.show);
  const closeDrawer = (next: boolean) => {
    detail.close(next);
    if (!next && resultLink != null) onResultLinkClose?.();
  };
  const closeDrawerForSwitch = () => {
    detail.close(false);
    if (resultLink != null) onResultLinkClose?.();
  };
  useReportOpen(detail.open, props.onDetailOpenChange);
  const { writes, onWritten } = props;
  // Without writes (the demo, sample data) a swipe asks nothing and changes nothing.
  const ask = (next: LanePending) => {
    if (writes) setPending(next);
  };
  const closePending = () => setPending(null);
  // The archive is read only while its list is open, and again after each restore.
  const archiveSheet = useArchiveSheet(
    pending?.kind === 'list',
    projectId,
    writes,
    onWritten,
    overlay.unhide,
  );
  const { backlogSend, backlogMove, moveNow, archiveOne, archiveSelected, notice, dismissNotice } =
    useMonitorWrites({
      writes,
      projectId,
      overlay,
      closePending,
      onWritten,
    });
  return (
    <PlanSheetHost>
      <main className="monitor-shell">
        <Header {...props.header} withSettings={false} logoOnly />
        {lampOpen ? (
          <LampScreen variant="phone" />
        ) : (
          <>
            <LaneTabs
              ref={tabsRef}
              lane={lane}
              controlsId={lanesId}
              counts={{
                backlog: ordered.backlog.length,
                todo: ordered.todo.length,
                doing: ordered.doing.length,
                done: ordered.done.length,
              }}
              onLaneChange={setLane}
            />
            <MonitorLanes
              id={lanesId}
              tabsRef={tabsRef}
              lanes={ordered}
              lane={lane}
              onLaneChange={setLane}
              onMove={(item, target) =>
                // A Backlog card goes to Todo through the send, which confirms an open question first.
                writes && item.task.taskStatus === 'backlog' && target === 'todo'
                  ? backlogMove.request(item.task.id)
                  : void moveNow(item, target)
              }
              onArchive={(item) => ask({ kind: 'archive', item })}
              onOpenDetail={(item, tab) => {
                detail.show(item, tab);
                props.onOpenDetail?.(item, tab);
              }}
              onRefresh={props.onRefresh}
              refreshing={props.refreshing}
              onSend={writes ? backlogSend.request : undefined}
              sendBusy={backlogSend.busy}
              onArchiveSelected={writes ? archiveSelected.archive : undefined}
              archiveBusy={archiveSelected.busy}
            />
          </>
        )}
        <TransientNotice message={notice} onDismiss={dismissNotice} />
        <TransientNotice
          message={archiveSelected.notice}
          onDismiss={archiveSelected.dismissNotice}
        />
        <BacklogSendLayer send={backlogSend} />
        <BacklogSendLayer send={backlogMove} />
        {writes && (
          <MonitorLaneDialogs
            pending={pending}
            projectName={props.projectName ?? ''}
            onCancel={closePending}
            onArchive={archiveOne}
            {...archiveSheet}
          />
        )}
        <Suspense fallback={null}>
          <detailDrawer.Component
            item={detail.target}
            open={detail.open}
            tab={detail.tab}
            onOpenChange={closeDrawer}
            onSwitchClose={closeDrawerForSwitch}
            focusResultVersion={
              resultLink != null && detail.target?.task.id === resultLink.taskId
                ? resultLink.version
                : null
            }
            onTabChange={detail.setTab}
            resolvers={props.readResolvers ?? unconnectedMonitorReadResolvers}
            problems={freshness.snapshotProblems}
          />
        </Suspense>
        <Freshness
          state={freshness.state}
          lastFetchedAt={freshness.lastFetchedAt}
          problemCount={freshness.snapshotProblems.length}
        />
        <PhoneNav
          settings={settings}
          archiveDisabled={!writes}
          open={pendingNavItem(pending) ?? (lampOpen ? 'lamp' : null)}
          onLamp={() => setLampOpen(true)}
          onArchive={() => ask({ kind: 'list' })}
          onBoard={() => setLampOpen(false)}
        />
      </main>
    </PlanSheetHost>
  );
}
