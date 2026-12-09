import { useId, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { shouldIgnoreTabSwipe } from '../../../shared/lib/gesture/tabSwipe';
import { useSwipePages } from '../../../shared/lib/gesture/useSwipePages';
import { cardStatusOf } from '../../../shared/model/cardStatus';
import type { EpicRef, Problem, ProjectId, TaskSummary } from '../../../shared/model/types';
import type { SectionSnapshot } from '../../../shared/data/core';
import { AssigneeLabel } from '../assignee/AssigneeLabel';
import { TaskAgentPicker } from '../assignee/TaskAgentPicker';
import { resolveHistoryImage } from '../../../shared/model/messageAttachment';
import { HistoryTimeline } from '../history/HistoryTimeline';
import { Button } from '@/shared/ui/button';
import { IconLabel } from '@/shared/ui/icon-label';
import { RowButton } from '@/shared/ui/row-button';
import { StatusLabel } from '../status/StatusLabel';
import { WaitingBadge } from '../status/WaitingBadge';
import { BodyDocumentView } from './BodyDocumentView';
import { DETAIL_TABS, type DetailTab, DetailTabs, panelId, tabId } from './DetailTabs';
import { DraftStatus } from './DraftStatus';
import { EpicTabView, type EpicTabStatus } from './EpicTabView';
import { AcceptanceTabView } from './AcceptanceTabView';
import { ResultsTab } from '../results/ResultsTab';
import { DetailSectionView } from './DetailSection';
import { DetailHeader } from './DetailHeader';
import { TaskUsageSection } from '../../../shared/usage/TaskUsage';
import { confirmExternalEdit } from '../api/edit';
import './detail.css';
import './epic-heading.css';

export interface TaskDetailViewProps {
  projectId: ProjectId;
  /** The card, as the Summary lists it. The text, conditions and history come from the sections below. */
  task: TaskSummary;
  /** The task's `document` section; read while the description or conditions tab is shown. */
  document: SectionSnapshot<'document'>;
  /** The task's `history` section; read while the history tab is shown. */
  history: SectionSnapshot<'history'>;
  /** The card's epic `document` section; read the first time the epic tab is shown. */
  epicDocument: SectionSnapshot<'document'>;
  onRetryDocument?: () => void;
  onRetryHistory?: () => void;
  onRetryEpicDocument?: () => void;
  tab: DetailTab;
  onTabChange(tab: DetailTab): void;
  onClose(): void;
  attachmentUrl?: (id: string) => string;
  problems?: readonly Problem[];
  /** The epics of the project, when they are read. Undefined while they load. */
  epics?: readonly EpicRef[];
  /** The epics could not be read: the epic tab offers to try again. */
  epicsFailed?: boolean;
  onRetryEpics?: () => void;
  /**
   * Draws the epic label of the header's first row and of the epic tab's heading. With `onOpenEpic`
   * the header's label opens the epic, and the tab's heading shows.
   */
  renderEpicLabel?: (epic: EpicRef) => ReactNode;
  /** Opens the epic's preview dialog (PC only). */
  onOpenEpic?: (epicId: string) => void;
  ownerName?: string;
  readOnlyDraft?: boolean;
  /** Lets the person check and uncheck the conditions; without it they are read-only. */
  onToggleCondition?: (conditionId: string, done: boolean) => Promise<unknown>;
  toolbar?: ReactNode;
  /**
   * The AI card's assigned agent and run button, drawn at the end of the row under the title. Without
   * it the row shows the assigned agent alone (the archive).
   */
  agentRun?: ReactNode;
  /**
   * An agent is working on the card: the agent button stays visible but disabled, and the conditions
   * say why they cannot be changed.
   */
  agentLocked?: boolean;
  /**
   * Lays the tabs' pages side by side and slides them with a finger or a pen, as the phone's task
   * drawer does (the PC board on a tablet). A mouse still selects text.
   */
  swipeTabs?: boolean;
  /** The result version a link points at; the results tab scrolls to it and highlights it. */
  focusResultVersion?: number | null;
  children?: ReactNode;
}

/** A press of a mouse: it selects text and drags nothing. */
function isMouse(event: Event): boolean {
  return event.type.startsWith('mouse') || (event as PointerEvent).pointerType === 'mouse';
}

/** Side-effect-free shared card display. Optional children are PC-only operations supplied by its host. */
export function TaskDetailView({
  projectId,
  task,
  document,
  history,
  epicDocument,
  onRetryDocument,
  onRetryHistory,
  onRetryEpicDocument,
  tab,
  onTabChange,
  onClose,
  attachmentUrl = (id) => `/api/projects/${projectId}/tasks/${task.id}/attachments/${id}`,
  problems = [],
  epics,
  epicsFailed = false,
  onRetryEpics,
  renderEpicLabel,
  onOpenEpic,
  ownerName,
  readOnlyDraft = true,
  onToggleCondition,
  toolbar,
  agentRun,
  agentLocked = false,
  swipeTabs = false,
  focusResultVersion = null,
  children,
}: TaskDetailViewProps) {
  const { t } = useTranslation();
  const idBase = useId();
  const carouselRef = useSwipePages(DETAIL_TABS, tab, onTabChange, {
    ignore: (target, root, event) =>
      isMouse(event) ||
      Boolean(window.getSelection()?.toString()) ||
      shouldIgnoreTabSwipe(target, root),
  });
  // The active panel scrolls the document; a long one is drawn only near the viewport.
  const [scroller, setScroller] = useState<HTMLElement | null>(null);
  const [confirmingExternalEdit, setConfirmingExternalEdit] = useState(false);
  const [externalEditError, setExternalEditError] = useState(false);
  const panelRef = (id: DetailTab) => (tab === id ? setScroller : undefined);
  const ownProblems = problems.filter((problem) =>
    problem.file.startsWith(`projects/${projectId}/tasks/${task.id}/`),
  );
  // The card's epic is looked up in the project's epics; a card without one has no epic tab content.
  const epic: EpicRef | null = task.epic
    ? (epics?.find((item) => item.id === task.epic?.id) ?? null)
    : null;
  const cardEpic = task.epic;
  const epicStatus: EpicTabStatus = !task.epic
    ? 'none'
    : epic
      ? 'ready'
      : epics === undefined && !epicsFailed
        ? 'loading'
        : 'failed';
  const content = (id: DetailTab): ReactNode => {
    switch (id) {
      case 'description':
        return (
          <BodyDocumentView
            document={document}
            onRetry={() => onRetryDocument?.()}
            acceptanceError={task.acceptanceError ?? false}
            problems={ownProblems}
            projectId={projectId}
            taskId={task.id}
            attachmentUrl={attachmentUrl}
            scrollParent={tab === id ? scroller : null}
          />
        );
      case 'epic':
        return (
          <EpicTabView
            projectId={projectId}
            epic={epic}
            status={epicStatus}
            document={epicDocument}
            onRetry={onRetryEpics}
            onRetryDocument={onRetryEpicDocument}
            scrollParent={tab === id ? scroller : null}
            active={tab === id}
            renderEpicLabel={renderEpicLabel}
            onOpenEpic={onOpenEpic}
          />
        );
      case 'results':
        return (
          <ResultsTab
            projectId={projectId}
            taskId={task.id}
            active={tab === id}
            refreshKey={(history.data ?? history.partial)?.items.length}
            attachmentUrl={attachmentUrl}
            focusVersion={focusResultVersion}
          />
        );
      case 'history':
        return (
          <>
            <TaskUsageSection
              projectId={projectId}
              taskId={task.id}
              active={tab === id}
              refreshKey={(history.data ?? history.partial)?.items.length}
            />
            <DetailSectionView snapshot={history} onRetry={() => onRetryHistory?.()}>
              {(data) => (
                <HistoryTimeline
                  events={data.items}
                  resolveAttachment={attachmentUrl}
                  resolveImage={(src) => resolveHistoryImage(projectId, src)}
                />
              )}
            </DetailSectionView>
          </>
        );
      case 'acceptance':
        return (
          <DetailSectionView snapshot={document} onRetry={() => onRetryDocument?.()}>
            {(data) => (
              <AcceptanceTabView
                task={{
                  acceptance: data.acceptance,
                  acceptanceError: task.acceptanceError ?? false,
                }}
                onToggle={onToggleCondition}
                resolveAttachment={attachmentUrl}
                lockedReason={agentLocked ? t('detail.lockedRunning') : undefined}
              />
            )}
          </DetailSectionView>
        );
    }
  };
  return (
    <aside className="detail detail-view" aria-label={t('detail.title')}>
      <DetailHeader
        identity={
          <>
            <span>
              {ownerName && <span className="detail__owner">{ownerName} · </span>}#{task.id}
            </span>
            {cardEpic &&
              renderEpicLabel &&
              (onOpenEpic ? (
                <RowButton
                  type="button"
                  className="detail__epic-link"
                  title={cardEpic.name}
                  onClick={() => onOpenEpic(cardEpic.id)}
                >
                  {renderEpicLabel(cardEpic)}
                </RowButton>
              ) : (
                renderEpicLabel(cardEpic)
              ))}
          </>
        }
        toolbar={toolbar}
        onClose={onClose}
      />
      <h2 className="detail__title" id="card-detail-title">
        {task.title}
      </h2>
      {/* One state, then who works on the card: an AI card's agent and run button, or a person's icon. */}
      <div className="detail__meta">
        <StatusLabel status={cardStatusOf(task)} />
        {task.waitingFor !== undefined && <WaitingBadge after={task.waitingFor} />}
        {task.assignee === 'human' ? (
          <AssigneeLabel assignee="human" />
        ) : agentRun ? (
          agentRun
        ) : task.assignedAgent ? (
          <TaskAgentPicker
            key={`${projectId}:${task.id}`}
            projectId={projectId}
            taskId={task.id}
            agent={task.assignedAgent}
            readOnly={task.taskStatus === 'done'}
            locked={agentLocked}
          />
        ) : null}
      </div>
      {readOnlyDraft && task.draft !== null && <DraftStatus />}
      {task.externalEdit && (
        <section className="detail__external-edit" role="status">
          <p>{t('detail.externalEditNotice')}</p>
          <Button
            type="button"
            variant="outline"
            size="s"
            busy={confirmingExternalEdit}
            disabled={document.version === null}
            onClick={() => {
              const version = document.version;
              if (version === null) return;
              setConfirmingExternalEdit(true);
              setExternalEditError(false);
              void confirmExternalEdit(projectId, task.id, version)
                .then(() => setExternalEditError(false))
                .catch(() => setExternalEditError(true))
                .finally(() => setConfirmingExternalEdit(false));
            }}
          >
            <IconLabel busy={confirmingExternalEdit}>{t('detail.externalEditConfirm')}</IconLabel>
          </Button>
          {externalEditError && <p role="alert">{t('detail.externalEditFailed')}</p>}
        </section>
      )}
      {children}
      <DetailTabs
        idBase={idBase}
        tab={tab}
        historyCount={(history.data ?? history.partial)?.items.length}
        onChange={onTabChange}
      />
      {swipeTabs ? (
        <div className="detail__pages" ref={carouselRef}>
          <div className="detail__track">
            {DETAIL_TABS.map((id) => (
              <div
                key={id}
                className="detail__viewport detail__page"
                role="tabpanel"
                id={panelId(idBase, id)}
                aria-labelledby={tabId(idBase, id)}
                aria-hidden={tab !== id}
                inert={tab !== id}
                ref={panelRef(id)}
              >
                {/* The neighbours are drawn too, so a swipe shows them while it moves. */}
                {Math.abs(DETAIL_TABS.indexOf(id) - DETAIL_TABS.indexOf(tab)) <= 1 && content(id)}
              </div>
            ))}
          </div>
        </div>
      ) : (
        DETAIL_TABS.map((id) => (
          <div
            key={id}
            className="detail__viewport"
            role="tabpanel"
            id={panelId(idBase, id)}
            aria-labelledby={tabId(idBase, id)}
            hidden={tab !== id}
            ref={panelRef(id)}
          >
            {tab === id && content(id)}
          </div>
        ))
      )}
    </aside>
  );
}
