import type { CSSProperties } from 'react';
import { brainstormActionSlot, modeIndicatorSlot } from './modeSlot';
import { MessageCenter } from '../features/tasks/messages/MessageCenter';
import { messagesApi as productMessagesApi } from '../features/tasks/messages/api';
import type { MessagesApi } from '../features/tasks/messages/model/messages';
import { Header } from '../shared/ui/app-header/Header';
import { ProjectSwitcher } from '../features/projects/switcher/ProjectSwitcher';
import { boardSettingsSlot } from './boardSettingsSlot';
import { useBoardVersions } from './useBoardVersions';
import { Board } from '../pages/board/ui/Board';
import { ArchiveList } from '../pages/archive/ui/ArchiveList';
import { EpicList } from '../pages/epics/ui/EpicList';
import { EpicDetailPanel, EpicDetailPlaceholder } from '../pages/epics/ui/EpicDetailPanel';
import { DetailPanel } from '../features/tasks/detail/DetailPanel';
import { RunLogHost } from '../features/tasks/detail/RunLogHost';
import { useCompactViewport } from '../shared/lib/viewport/useNarrowViewport';
import { ResizeHandle } from '../shared/ui/resize-handle/ResizeHandle';
import { StatusBar } from '../shared/ui/status-bar/StatusBar';
import { StalePageNotice } from '../shared/ui/stale-page-notice/StalePageNotice';
import { isProjectId } from './model/projectSession';
import { EpicBadge } from '../features/epics/label/EpicBadge';
import type { EpicRef, ProjectId } from '../shared/api/contracts';
import type { AppControllerModel, AppWorkspaceActions } from './contracts';

/**
 * The board's band of messages, with the list it opens.
 * The PC band has no Ask button: "Ask AI" is in the header.
 */
function boardBand(model: AppControllerModel, messagesApi: MessagesApi) {
  const { messages, activeId, boardData } = model;
  if (boardData === null || !isProjectId(activeId)) return null;
  return (
    <MessageCenter
      projectId={activeId}
      messages={boardData.messages}
      variant="board"
      panel={messages.panel}
      api={messagesApi}
      onChanged={() => model.refreshProject(activeId)}
      resolveAttachment={(message, id) =>
        message.tasks[0] === undefined
          ? null
          : `/api/projects/${activeId}/tasks/${message.tasks[0]}/attachments/${id}`
      }
    />
  );
}

/** The epic label of the task detail's epic tab heading. */
const renderEpicLabel = (epic: EpicRef) => <EpicBadge epic={epic} className="detail__epic-label" />;

export function BoardWorkspace({
  model,
  actions,
  messagesApi = productMessagesApi,
}: {
  model: AppControllerModel;
  actions: AppWorkspaceActions;
  /** The messages and summaries API; a Story passes samples, as it has no product API. */
  messagesApi?: MessagesApi;
}) {
  const {
    session,
    projects,
    board,
    archive,
    tasks,
    selected,
    archivedSelected,
    selectedEpic,
    activeId,
    known,
    boardData,
    archiveVisible,
    epicsVisible,
    detailShown,
    stalePage,
    isMockTask,
    mockInitial,
    barStatus,
    message,
    retry,
    connected,
    streamDown,
    width,
    bodyRef,
    attachLayoutRef,
    startDrag,
    moveDrag,
    endDrag,
    restoreFailure,
  } = model;
  const operation = session.operation;
  // On a tablet or a narrow window an empty detail panel would take 280 to 360px and push the Doing
  // and Done lanes out of view; it is shown when a card, an epic or an archived task is open.
  const compact = useCompactViewport();
  const nothingOpen = epicsVisible
    ? selectedEpic === null
    : archiveVisible
      ? archivedSelected === null
      : selected === null;
  const detailHidden = compact && model.view === 'board' && nothingOpen;
  const planned = useBoardVersions(model);
  const projectSwitcher = (
    <ProjectSwitcher
      projects={projects.projects ?? []}
      activeProjectId={known ? activeId : null}
      disabled={operation !== null || session.answerLeases.length > 0}
      onSelect={actions.onSelectProject}
    />
  );
  return (
    // The run log is hosted here: opening it closes the card detail, which would take it down too.
    <RunLogHost kind="dialog" onOpen={actions.onCloseDetails}>
      {stalePage ? <StalePageNotice /> : null}
      <Header
        menu
        projects={
          projects.projects.length > 0 || model.view === 'no-projects' ? projects.projects : null
        }
        activeProjectId={known ? activeId : null}
        switchDisabled={operation !== null}
        projectSwitcher={projectSwitcher}
        versionSlot={planned.versionSlot}
        statusSlot={modeIndicatorSlot(known ? activeId : null)}
        settings={boardSettingsSlot}
        canAdd={session.viewMode === 'board' && model.view === 'board'}
        viewMode={session.viewMode}
        onBack={actions.onBack}
        onAdd={actions.onAdd}
        onArchive={actions.onArchive}
        onEpics={actions.onEpics}
        // Docs open the project's files on this computer; the demo has no such files.
        onDocs={import.meta.env.MODE === 'demo' ? undefined : actions.onDocs}
      />
      <div
        className="app__body"
        data-detail={detailShown && !detailHidden ? 'shown' : 'hidden'}
        ref={bodyRef}
        style={{ '--detail-width': `${width}px` } as CSSProperties}
      >
        {epicsVisible ? (
          <EpicList
            epics={boardData?.epics}
            counts={boardData?.epicTaskCounts ?? {}}
            status={board.status}
            fetchFailed={board.fetchFailed}
            selectedId={session.epicSelectedId}
            onSelect={actions.onSelectEpic}
            onRetry={board.reload}
            layoutRef={attachLayoutRef}
          />
        ) : archiveVisible ? (
          <ArchiveList
            pages={archive}
            selectedId={session.archiveSelectedId}
            onSelect={actions.onSelectArchiveCard}
            layoutRef={attachLayoutRef}
          />
        ) : (
          <Board
            message={message}
            tasks={planned.filterTasks(tasks)}
            selectedId={selected?.id ?? null}
            onSelect={actions.onSelectCard}
            onRetry={retry}
            layoutRef={attachLayoutRef}
            projectId={activeId as ProjectId}
            onAnswer={model.messages.openForTask}
            renderVersion={planned.renderVersion}
            band={boardBand(model, messagesApi)}
            onOpenEpic={actions.onOpenEpic}
            onMove={actions.onMove}
            onReorder={actions.onReorder}
            onArchiveSelected={actions.onArchiveSelected}
            archiveBusy={actions.archiveBusy}
            onSend={actions.onSend}
            onMoveBacklog={actions.onMoveBacklog}
            sendBusy={actions.sendBusy}
          />
        )}
        {epicsVisible && activeId && !detailHidden ? (
          <>
            <ResizeHandle startDrag={startDrag} moveDrag={moveDrag} endDrag={endDrag} />
            {selectedEpic === null ? (
              <EpicDetailPlaceholder />
            ) : (
              <EpicDetailPanel
                projectId={activeId}
                epic={selectedEpic}
                onEdit={actions.onEditEpic}
                onFinalize={actions.onFinalizeEpic}
                operations={model.operations}
                onDelete={actions.onDeleteEpic}
                onClose={actions.onCloseEpic}
                backlogCount={boardData?.epicTaskCounts[selectedEpic.id]?.backlog ?? 0}
                counts={boardData?.epicTaskCounts[selectedEpic.id]}
                onSendBacklog={() => actions.onSendEpic(selectedEpic.id)}
                sendBusy={actions.sendBusy}
                toolbarExtra={brainstormActionSlot(activeId, {
                  type: 'epic',
                  id: selectedEpic.id,
                })}
              />
            )}
          </>
        ) : null}
        {!epicsVisible && detailShown && !detailHidden ? (
          <>
            <ResizeHandle startDrag={startDrag} moveDrag={moveDrag} endDrag={endDrag} />
            <DetailPanel
              projectId={known ? activeId : null}
              task={archiveVisible ? archivedSelected : selected}
              variant={
                archiveVisible
                  ? archive.status === 'ready'
                    ? 'card'
                    : 'state'
                  : model.view === 'board'
                    ? 'card'
                    : 'state'
              }
              operations={model.operations}
              problems={archiveVisible ? [] : (boardData?.problems ?? [])}
              epics={archiveVisible ? archive.data?.epics : boardData?.epics}
              epicsFailed={
                archiveVisible
                  ? archive.status === 'error'
                  : boardData === null && Boolean(activeId)
              }
              focusResultVersion={
                !archiveVisible &&
                selected !== null &&
                model.resultLink?.projectId === activeId &&
                model.resultLink.taskId === selected.id
                  ? model.resultLink.version
                  : null
              }
              focusResults={
                !archiveVisible &&
                selected !== null &&
                model.resultLink?.projectId === activeId &&
                model.resultLink.taskId === selected.id &&
                model.resultLink.tab === 'results' &&
                model.resultLink.version === null
              }
              focusHistory={
                !archiveVisible &&
                selected !== null &&
                model.resultLink?.projectId === activeId &&
                model.resultLink.taskId === selected.id &&
                model.resultLink.tab === 'history'
              }
              onRetryEpics={actions.onRetryEpics}
              onPreview={actions.onPreviewTask}
              onOpenEpic={actions.onOpenEpic}
              renderEpicLabel={renderEpicLabel}
              onChanged={actions.onTaskChanged}
              onSend={(id) => actions.onMoveBacklog(id)}
              sendBusy={actions.sendBusy}
              toolbarExtra={
                !archiveVisible && selected !== null && !isMockTask
                  ? brainstormActionSlot(known ? activeId : null, {
                      type: 'task',
                      id: String(selected.id),
                    })
                  : undefined
              }
              archived={archiveVisible}
              operationSaving={operation?.saving ?? false}
              restoreFailed={Boolean(
                restoreFailure?.projectId === activeId &&
                  restoreFailure.taskId === archivedSelected?.id,
              )}
              onRemove={actions.onRemove}
              onRestore={actions.onRestore}
              onClose={actions.onCloseDetails}
              initialConfirm={isMockTask ? mockInitial?.confirm : undefined}
              initialDeleteFailed={isMockTask ? mockInitial?.deleteFail : undefined}
            />
          </>
        ) : null}
      </div>
      <StatusBar
        status={archiveVisible ? archive.status : epicsVisible ? board.status : barStatus}
        taskCount={
          archiveVisible
            ? (archive.data?.total ?? 0)
            : epicsVisible
              ? (boardData?.epics.length ?? 0)
              : tasks.length
        }
        countKind={archiveVisible ? 'archive' : epicsVisible ? 'epics' : 'board'}
        connected={
          archiveVisible
            ? !streamDown && !archive.fetchFailed
            : epicsVisible
              ? !streamDown && !board.fetchFailed
              : connected
        }
        lastSyncedAt={archiveVisible ? archive.lastSyncedAt : board.lastSyncedAt}
        note={
          archiveVisible
            ? undefined
            : model.view === 'board'
              ? undefined
              : model.view === 'projects-loading' || model.view === 'projects-error'
                ? undefined
                : model.view === 'no-projects'
                  ? 'noProjects'
                  : model.view === 'resolving'
                    ? 'boardLoading'
                    : model.view === 'not-found'
                      ? 'noSelection'
                      : model.view === 'board-loading'
                        ? 'boardLoading'
                        : model.view === 'board-error' && model.barStatus === 'error'
                          ? undefined
                          : 'notSynced'
        }
      />
    </RunLogHost>
  );
}
