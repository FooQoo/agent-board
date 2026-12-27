import type { HeaderSettings } from '../../shared/ui/app-header/Header';
import { useCallback, useEffect, useMemo, useState } from 'react';
import type { ProjectId } from '../../shared/model/types';
import { httpStatusOf } from '../../shared/api/httpStatus';
import { DataProvider, usePresentationHold, useSummary } from '../../shared/data/react';
import type { ConnectionState, DataAdapter } from '../../shared/data/core';
import {
  applyPreferenceEvent,
  syncPreferences,
  type PreferencesEndpoint,
} from '../../shared/preferences';
import type { ResultLinkTarget } from '../../shared/lib/result-link/resultLink';
import type {
  MonitorHeaderProps,
  MonitorReadResolvers,
  MonitorViewProps,
  MonitorWrites,
} from './contracts';
import { MonitorView } from './View';
import { monitorFreshness } from './model/freshness';
import {
  filterByVersion,
  useVersionFilter,
  HeaderReleaseVersion,
  PlanContext,
} from '@/features/versions';
import { selectMonitorTasks } from '@/features/tasks';
import { monitorTasksOf } from './model/summary';
import { planProject } from './model/planProject';

/** A hook that reloads the page for a newer build (`served`), unless the page is `busy`. The entry supplies it. */
export type BuildReloadHook = (served: string | null, busy: boolean) => void;

/**
 * What the screen takes from the app that shows it: where attachments are read and which
 * acceptance condition write it uses, and where the language and theme are saved. The monitor app and the board app each give their own.
 */
export interface MonitorEnvironment {
  readResolvers: MonitorReadResolvers;
  /** Where the language and theme are saved; `undefined` keeps them in this browser only. */
  preferences?: PreferencesEndpoint;
  /** Moves and archives from the lanes; without them the lanes only read. */
  writes?: MonitorWrites;
  /** The header's settings dialog; without it, the plain one that saves through `preferences`. */
  settings?: HeaderSettings;
  /** Show the planned version on each card (read only). The board app turns it on. */
  planning?: boolean;
}

export interface MonitorScreenProps extends MonitorEnvironment {
  projectId: ProjectId;
  useBuildReload: BuildReloadHook;
  /** The build the server named; `null` when the app reloads for a new build itself. */
  build: string | null;
  stream: ConnectionState;
  /** The project is gone: the app replaces the screen. */
  onNotFound(): void;
  /** The header's project switcher, when the app offers one. */
  header?: MonitorHeaderProps;
  /** The result a link points at: the drawer opens on it once its task is listed. */
  resultLink?: ResultLinkTarget | null;
  /** The drawer of the link's task was closed: the app takes the link out of the address. */
  onResultLinkClose?: () => void;
}

export interface MonitorProjectProps extends MonitorEnvironment {
  projectId: ProjectId;
  /** How this project is read. Stable for the life of the screen. */
  adapter: DataAdapter;
  useBuildReload: BuildReloadHook;
  /** The project is gone: the screen is replaced by the error screen, which also ends the stream. */
  onNotFound(): void;
  /** The header's project switcher and version slot, when the app offers them. */
  header?: MonitorHeaderProps;
}

/**
 * One project on the phone, in the monitor app. It brings its own data layer; the board app draws `MonitorScreen` inside its own.
 */
export function MonitorProject(props: MonitorProjectProps) {
  const [build, setBuild] = useState<string | null>(null);
  const [stream, setStream] = useState<ConnectionState>('connecting');
  const { preferences } = props;
  const onReady = useCallback(
    (served: string) => {
      setBuild(served);
      // The saved language and theme come from the PC each time the stream is ready.
      if (preferences) void syncPreferences(preferences);
    },
    [preferences],
  );
  const onPreferences = useCallback((event: unknown) => applyPreferenceEvent(event as Event), []);
  return (
    <DataProvider
      adapter={props.adapter}
      onReady={onReady}
      onPreferences={onPreferences}
      onConnectionState={setStream}
    >
      <MonitorScreen {...props} build={build} stream={stream} />
    </DataProvider>
  );
}

/**
 * The phone screen of one project, drawn from the Summary the data layer above it holds, with the
 * Details a person opened.
 */
export function MonitorScreen({
  projectId,
  readResolvers,
  preferences,
  useBuildReload,
  onNotFound,
  build,
  stream,
  header,
  writes,
  settings,
  planning = false,
  resultLink,
  onResultLinkClose,
}: MonitorScreenProps) {
  const summary = useSummary(projectId);
  const [detailOpen, setDetailOpen] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const [lastFetchedAt, setLastFetchedAt] = useState<string | null>(null);

  // A drawer keeps the list as it is; the data layer applies what arrived 3 seconds after it is
  // gone. Reloading for a new build waits for it too.
  usePresentationHold(detailOpen, 'drawer');
  useBuildReload(build, detailOpen);

  const gone = httpStatusOf(summary.error) === 404;
  useEffect(() => {
    if (gone) onNotFound();
  }, [gone, onNotFound]);

  const data = summary.summary;
  useEffect(() => {
    if (data !== null) setLastFetchedAt(new Date().toISOString());
  }, [data]);

  const allTasks = useMemo(() => (data === null ? [] : monitorTasksOf(data)), [data]);
  // The version filter is this screen's own view, as on the PC board: it starts as the release
  // version, keeps the unplanned cards, and never filters the Backlog.
  const { filter, setFilter } = useVersionFilter(projectId, data?.project.releaseVersion ?? null);
  const tasks = useMemo(() => {
    const kept = new Set(
      filterByVersion(
        allTasks.map((entry) => entry.task),
        filter,
      ),
    );
    return allTasks.filter((entry) => kept.has(entry.task));
  }, [allTasks, filter]);
  const freshness = monitorFreshness({
    state: summary.state,
    hasData: data !== null,
    problems: data?.problems ?? [],
    projectId,
    stream,
    lastFetchedAt,
  });
  // Kept between renders: the lanes' overlay tells a newer read from the one it saw by identity, so a
  // render that read nothing new must hand it the same arrays.
  const visible = useMemo(() => selectMonitorTasks(tasks), [tasks]);
  const refresh = useCallback(async () => {
    setRefreshing(true);
    try {
      await summary.refresh();
    } finally {
      setRefreshing(false);
    }
  }, [summary.refresh]);
  const props: MonitorViewProps = {
    summary:
      data === null || freshness.state === 'partial'
        ? null
        : {
            backlog: visible.backlog.length,
            todo: visible.todo.length,
            doing: visible.doing.length,
            done: visible.done.length,
          },
    ...visible,
    projectId,
    readResolvers,
    preferences,
    settings,
    header: header && {
      ...header,
      versionSlot: (
        <HeaderReleaseVersion projectId={projectId} filter={filter} onFilter={setFilter} phone />
      ),
    },
    resultLink,
    onResultLinkClose,
    freshness,
    onRefresh: () => void refresh(),
    refreshing,
    onDetailOpenChange: setDetailOpen,
    writes,
    projectName: header?.projects?.find((project) => project.id === projectId)?.name ?? '',
    onWritten: () => void summary.refresh(),
  };
  return (
    <PlanContext.Provider value={planProject(planning, data)}>
      <MonitorView {...props} />
    </PlanContext.Provider>
  );
}
