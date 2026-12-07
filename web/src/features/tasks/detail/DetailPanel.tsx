import { ArchiveRestoreIcon } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';
import { useWrite } from '../../../shared/data/react/use-write';
import { setAcceptance } from '../api/edit';
import { noOperations, type OperationControls } from '../../../shared/lib/operations/operations';
import type { EpicRef, Problem, ProjectId, TaskSummary } from '../../../shared/api/contracts';
import type { SectionSnapshot } from '../../../shared/data/core/types';
import { useEpicDetail, useTaskDetail } from '../../../shared/data/react';
import { DeleteButton } from '../delete/DeleteButton';
import { DeleteConfirm } from '../delete/DeleteConfirm';
import { useLinkedTab } from './useLinkedTab';
import { TaskDetailView } from './TaskDetailView';
import { DraftBanner } from './DraftBanner';
import { useFinalizeDraft } from './useFinalizeDraft';
import { BacklogBanner } from './BacklogBanner';
import { PreviewAction } from './PreviewAction';
import { TaskAgentRun } from './TaskAgentRun';
import './detail.css';

/** What a screen needs to draw the run button of a card in its detail header. */
export interface RunButtonSlot {
  projectId: string;
  task: TaskSummary;
  disabled: boolean | undefined;
  /** The card's `document` section, which carries what the run button first shows. */
  document: SectionSnapshot<'document'>;
}

export interface DetailPanelProps {
  projectId: ProjectId | null;
  task: TaskSummary | null;
  variant?: 'card' | 'state';
  operations?: OperationControls;
  onClose: () => void;
  onPreview?: (task: TaskSummary) => void;
  /** The epic tab's Open full screen button was pressed. The app opens the epic's preview. */
  onOpenEpic?: (epicId: string) => void;
  /** Draws the run button beside the agent in the header. The caller supplies it; without it there is none. */
  renderRunButton?: (slot: RunButtonSlot) => ReactNode;
  /** Draws the epic label of the epic tab's heading. The caller supplies it. */
  renderEpicLabel?: (epic: EpicRef) => ReactNode;
  /** A draft toggle or an answer was saved: the board should be fetched again. */
  onChanged?: () => void;
  /** Runs archive/delete through the app's project-bound lifecycle operation. */
  onRemove: (action: 'archive' | 'delete', task: TaskSummary) => Promise<boolean>;
  /** Mock mode only: open the delete confirmation immediately. */
  initialConfirm?: boolean;
  /** Mock mode only: show the delete failure message immediately. */
  initialDeleteFailed?: boolean;
  /** Resolves owned attachments for the body and the attachment list. */
  attachmentUrl?: (id: string) => string;
  /** Archive view changes the destructive action to permanent deletion. */
  archived?: boolean;
  /** The board's format defects. The ones of this card's files are shown above its body. */
  problems?: readonly Problem[];
  /** The project's epics, for the epic tab. Undefined while the board is loading. */
  epics?: readonly EpicRef[];
  epicsFailed?: boolean;
  onRetryEpics?: () => void;
  onRestore?: () => void;
  operationSaving?: boolean;
  restoreSaving?: boolean;
  restoreFailed?: boolean;
  /** The result version a link points at: the panel opens its results tab on it. */
  focusResultVersion?: number | null;
  /** A history link: the panel opens its history tab. */
  focusHistory?: boolean;
  /** Sends this Backlog card to Todo; the app confirms a warning and shows the result. */
  onSend?: (id: number) => void;
  sendBusy?: boolean;
  /** A link to the results as a whole (no version): the panel opens its results tab. */
  focusResults?: boolean;
}

export function DetailPanel({
  projectId,
  task,
  variant = 'card',
  operations = noOperations,
  problems = [],
  ...rest
}: DetailPanelProps) {
  const { t } = useTranslation();
  if (task === null || projectId === null) {
    return (
      <aside
        className={`detail detail--empty${variant === 'state' ? ' detail--state' : ''}`}
        aria-label={t('detail.title')}
      >
        <p className="detail__empty-message">
          {t(variant === 'state' ? 'detail.selectPromptState' : 'detail.selectPrompt')}
        </p>
      </aside>
    );
  }
  return (
    <DetailBody
      key={`${projectId}:${task.id}`}
      projectId={projectId}
      operations={operations}
      task={task}
      problems={problems}
      {...rest}
    />
  );
}

interface DetailBodyProps
  extends Omit<DetailPanelProps, 'task' | 'variant' | 'operations' | 'projectId' | 'problems'> {
  projectId: ProjectId;
  task: TaskSummary;
  operations: OperationControls;
  problems: readonly Problem[];
}

type ConfirmState = 'closed' | 'initial' | 'user';

function DetailBody({
  projectId,
  task,
  operations,
  onClose,
  onPreview,
  onOpenEpic,
  renderEpicLabel,
  renderRunButton,
  onChanged,
  onRemove,
  initialConfirm,
  initialDeleteFailed,
  attachmentUrl,
  archived,
  onRestore,
  operationSaving,
  restoreSaving,
  restoreFailed,
  problems,
  epics,
  epicsFailed,
  onRetryEpics,
  focusResultVersion = null,
  focusHistory = false,
  onSend,
  sendBusy,
  focusResults = false,
}: DetailBodyProps) {
  const { t } = useTranslation();
  const [tab, setTab] = useLinkedTab(focusResultVersion, focusResults, focusHistory);
  const [confirm, setConfirm] = useState<ConfirmState>(initialConfirm ? 'initial' : 'closed');
  const deleteButton = useRef<HTMLButtonElement>(null);
  const restoreFocus = useRef(false);
  const operationsRef = useRef(operations);
  operationsRef.current = operations;
  const confirming = confirm !== 'closed';
  // Opening the drawer reads the whole task and its epic once, so every tab shows at once; the tabs only
  // choose what they show.
  const detail = useTaskDetail(projectId, task.id);
  const epicDetail = useEpicDetail(projectId, task.epic?.id ?? null);
  // The open confirmation is an operation: the project cannot change until it is done or cancelled.
  useEffect(() => {
    if (!confirming) return;
    const id = operationsRef.current.begin(archived ? 'delete' : 'archive', projectId);
    return () => {
      operationsRef.current.end(id);
    };
  }, [archived, confirming, projectId]);

  useEffect(() => {
    if (confirm === 'closed' && restoreFocus.current) {
      restoreFocus.current = false;
      deleteButton.current?.focus();
    }
  }, [confirm]);

  const { draftSaving, draftFailed, finalizeDraft } = useFinalizeDraft(
    projectId,
    task.id,
    onChanged,
  );

  // While an agent works on the card, the person cannot check conditions, reassign it, or archive
  // it; the controls stay visible but disabled, and come back as soon as the run ends.
  const running = task.agentStatus === 'running';

  // The person may check and uncheck conditions on any task that is not archived or running.
  // A refusal rejects to the checkbox, which shows it; a save that went through reads the
  // Detail and the board again.
  const condition = useWrite<unknown, { conditionId: string; done: boolean }>({
    mutationFn: ({ conditionId, done }) => setAcceptance(projectId, task.id, conditionId, done),
    onSuccess: () => {
      void detail.refresh();
      onChanged?.();
    },
  });
  const toggleCondition = (conditionId: string, done: boolean) =>
    condition.mutateAsync({ conditionId, done });

  return (
    <TaskDetailView
      projectId={projectId}
      task={task}
      document={detail.document}
      history={detail.history}
      epicDocument={epicDetail.document}
      onRetryDocument={() => void detail.refresh()}
      onRetryHistory={() => void detail.refresh()}
      onRetryEpicDocument={() => void epicDetail.refresh()}
      tab={tab}
      onTabChange={setTab}
      swipeTabs
      focusResultVersion={focusResultVersion}
      onClose={onClose}
      epics={epics}
      epicsFailed={epicsFailed}
      onRetryEpics={onRetryEpics}
      readOnlyDraft={false}
      onToggleCondition={archived || running ? undefined : toggleCondition}
      onOpenEpic={onOpenEpic}
      renderEpicLabel={renderEpicLabel}
      agentRun={
        archived ? undefined : (
          <TaskAgentRun
            projectId={projectId}
            task={task}
            agentLocked={running}
            runButton={renderRunButton?.({
              projectId,
              task,
              disabled: operationSaving,
              document: detail.document,
            })}
          />
        )
      }
      agentLocked={running}
      toolbar={
        archived ? (
          <div className="detail__toolbar" role="toolbar" aria-label={t('detail.toolbar')}>
            <PreviewAction onPreview={() => onPreview?.(task)} />
            {onRestore && (
              <Button
                type="button"
                variant="outline"
                size="s"
                className="detail__tool detail__tool--text detail__restore"
                title={t('archive.restore')}
                busy={restoreSaving}
                disabled={operationSaving}
                onClick={onRestore}
              >
                {restoreSaving ? (
                  <SpinnerIcon size="inherit" />
                ) : (
                  <ArchiveRestoreIcon aria-hidden="true" />
                )}
                {t('archive.restore')}
              </Button>
            )}
            <DeleteButton
              ref={deleteButton}
              action="delete"
              disabled={operationSaving}
              onClick={() => setConfirm('user')}
            />
          </div>
        ) : (
          <div className="detail__toolbar" role="toolbar" aria-label={t('detail.toolbar')}>
            <PreviewAction onPreview={() => onPreview?.(task)} />
            <DeleteButton
              ref={deleteButton}
              action="archive"
              disabled={operationSaving || running}
              disabledReason={running ? t('detail.lockedRunning') : undefined}
              onClick={() => setConfirm('user')}
            />
          </div>
        )
      }
      problems={problems}
      attachmentUrl={attachmentUrl}
    >
      {task.taskStatus === 'backlog' && !archived && (
        <BacklogBanner busy={sendBusy} onSend={onSend ? () => onSend(task.id) : undefined} />
      )}
      {task.draft !== null && !archived && (
        <DraftBanner
          busy={draftSaving}
          failed={draftFailed}
          onFinalize={() => void finalizeDraft()}
        />
      )}
      {archived && restoreFailed && (
        <p className="detail__error" role="alert">
          {t('archive.restoreError')}
        </p>
      )}
      {confirming && (
        <DeleteConfirm
          task={task}
          action={archived ? 'delete' : 'archive'}
          saving={operationSaving ?? false}
          focusOnMount={confirm === 'user'}
          initialFailed={initialDeleteFailed}
          onCancel={() => {
            restoreFocus.current = true;
            setConfirm('closed');
          }}
          onConfirm={() => onRemove(archived ? 'delete' : 'archive', task)}
        />
      )}
      {draftFailed && task.draft === null && (
        <p className="detail__error" role="alert">
          {t('detail.saveError')}
        </p>
      )}
    </TaskDetailView>
  );
}
