import { useId, useRef, useState } from 'react';
import { Header } from '../../../shared/ui/app-header/Header';
import { sheetSettingsSlot } from '@/features/settings';
import { LampScreen } from '@/features/lamp';
import type { ColumnName } from '../../../shared/model/types';
import type { MonitorTask, MonitorViewProps } from '../contracts';
import { LaneTabs } from './LaneTabs';
import { PhoneNav } from './PhoneNav';
import type { ArchiveSheetData } from './ArchiveListSheet';
import { MonitorLaneDialogs, type LanePending, pendingNavItem } from './MonitorLaneDialogs';
import { MonitorLanes, type LaneItems, type MonitorLanesProps } from './MonitorLanes';
import type { MonitorSection } from './MonitorSectionHeader';
import './monitor-lanes.css';

export interface MonitorLanesScreenProps
  extends Pick<
    MonitorLanesProps,
    'previewRevealed' | 'previewBulkDrag' | 'previewPull' | 'onRefresh' | 'refreshing' | 'onSend'
  > {
  lanes: LaneItems;
  projectName: string;
  /** The lane the screen opens on. After that the tabs and the swipes own it. */
  initialLane?: MonitorSection;
  /** A confirmation the screen opens with (a story's still picture of it). */
  initialPending?: LanePending;
  header?: MonitorViewProps['header'];
  onOpenDetail?: MonitorViewProps['onOpenDetail'];
  /** The writes. A move is made at once; an archive is asked for only after the person confirmed. */
  onMove: (item: MonitorTask, target: ColumnName) => Promise<void>;
  onArchive: (item: MonitorTask) => Promise<boolean>;
  onArchiveSelected: (ids: number[]) => Promise<boolean>;
  /** The archive list the bar's Archive item opens, and the write that restores from it. */
  archive?: ArchiveSheetData;
  onRestore?: (taskId: number) => Promise<void>;
}

/**
 * The phone monitor with one lane on screen: header, the lane tabs, the lanes
 * and their archive confirmations. It holds the lane on screen and the confirmation that is open, and
 * leaves the data and the writes to its parent. It is not connected to the live monitor yet.
 */
export function MonitorLanesScreen({
  lanes,
  projectName,
  initialLane = 'todo',
  initialPending = null,
  header,
  onOpenDetail,
  onMove,
  onArchive,
  onArchiveSelected,
  archive,
  onRestore,
  previewRevealed,
  previewBulkDrag,
  previewPull,
  onRefresh,
  refreshing,
  onSend,
}: MonitorLanesScreenProps) {
  const lanesId = useId();
  const tabsRef = useRef<HTMLDivElement>(null);
  const [lane, setLane] = useState<MonitorSection>(initialLane);
  const [pending, setPending] = useState<LanePending>(initialPending);
  const [lampOpen, setLampOpen] = useState(false);
  const close = () => setPending(null);
  return (
    <main className="monitor-shell">
      <Header {...header} withSettings={false} />
      {lampOpen ? (
        <LampScreen variant="phone" />
      ) : (
        <>
          <LaneTabs
            ref={tabsRef}
            lane={lane}
            controlsId={lanesId}
            counts={{
              backlog: lanes.backlog.length,
              todo: lanes.todo.length,
              doing: lanes.doing.length,
              done: lanes.done.length,
            }}
            onLaneChange={setLane}
          />
          <MonitorLanes
            id={lanesId}
            tabsRef={tabsRef}
            lanes={lanes}
            lane={lane}
            onLaneChange={setLane}
            onMove={(item, target) => void onMove(item, target)}
            onArchive={(item) => setPending({ kind: 'archive', item })}
            onOpenDetail={onOpenDetail}
            onArchiveSelected={onArchiveSelected}
            previewRevealed={previewRevealed}
            previewBulkDrag={previewBulkDrag}
            previewPull={previewPull}
            onRefresh={onRefresh}
            refreshing={refreshing}
            onSend={onSend}
          />
        </>
      )}
      <PhoneNav
        settings={sheetSettingsSlot}
        archiveDisabled={archive === undefined}
        open={pendingNavItem(pending) ?? (lampOpen ? 'lamp' : null)}
        onLamp={() => setLampOpen(true)}
        onArchive={() => setPending({ kind: 'list' })}
        onBoard={() => setLampOpen(false)}
      />
      <MonitorLaneDialogs
        pending={pending}
        projectName={projectName}
        onCancel={close}
        archive={archive}
        onRestore={onRestore}
        onArchive={async (item) => {
          const ok = await onArchive(item);
          if (ok) close();
          return ok;
        }}
      />
    </main>
  );
}
