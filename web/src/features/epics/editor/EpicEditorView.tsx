import { Button } from '@/shared/ui/button';
import { useTranslation } from 'react-i18next';
import { type ReactNode, useState } from 'react';
import { epicInk } from '../model/epic';
import type { Epic } from '../../../shared/api/contracts';
import { DiscardConfirm } from '../../../shared/ui/editor/DiscardConfirm';
import { EditorBody } from '../../../shared/ui/editor/EditorBody';
import { EPIC_DOCUMENT_LIMIT } from '../../../shared/ui/editor/limits';
import { EditorShell } from '../../../shared/ui/editor/EditorShell';
import { EditorStatus, type EditorStatusLine } from '../../../shared/ui/editor/EditorStatus';
import { StateChip } from '../../../shared/ui/editor/StateChip';
import { CollapsibleSection } from '../../../shared/ui/editor/CollapsibleSection';
import { EpicProgressList, type ProgressTaskRenderer } from './EpicProgressList';
import { EpicColorPicker } from './EpicColorPicker';
import { EpicRunPanel, type RunLogRenderer } from '../run/EpicRunPanel';
import { ListOrderedIcon, TagIcon } from 'lucide-react';
import type { RenderPlanField } from '../../../shared/ui/editor/planField';
import type { useEpicEditor } from './useEpicEditor';

type EpicEditorState = ReturnType<typeof useEpicEditor>;

/** The hour and minute of the time the screen last followed a change. */
function clock(time: Date, language: string): string {
  return time.toLocaleTimeString(language, { hour: '2-digit', minute: '2-digit' });
}

export function EpicEditorView({
  epic,
  state,
  renderTask,
  renderPlan,
  renderRunLog,
  hasRunLogAction = false,
  projectId = '',
}: {
  epic: Epic;
  state: EpicEditorState;
  renderTask: ProgressTaskRenderer;
  renderPlan?: RenderPlanField;
  /** Draws the log of the epic's run; without it the run control has no log button. */
  renderRunLog?: RunLogRenderer;
  /** True when the caller opens the epic's run log in an outer host after closing this editor. */
  hasRunLogAction?: boolean;
  /** Names the project so the progress table can run the epic in order; without it there is no control. */
  projectId?: string;
}) {
  const { t, i18n } = useTranslation();
  // The planned versions fold, like the progress and the images, so they leave the column its height.
  const [planOpen, setPlanOpen] = useState(false);
  const {
    editor,
    panel,
    setPanel,
    name,
    setName,
    color,
    setColor,
    epicDocument,
    setEpicDocument,
    waveRows,
    unlisted,
    changeWaves,
    dirty,
    overLimit,
    canSave,
    finalizePending,
    problem,
    retryLock,
    locked,
    updatedAt,
    version,
    discardAndLeave,
    close,
    validName,
    saving,
    error,
    run,
    pendingLeave,
    setPendingLeave,
    requestOpenTask,
    requestOpenRunLog,
    attachmentState,
    removeAttachment,
    planPending,
    onPlanPending,
    planDraft,
    onPlanDraft,
  } = state;

  const lines: EditorStatusLine[] =
    problem === 'conflict'
      ? [
          { tone: 'error', text: t('editor.conflictEpic') },
          { tone: 'info', text: t('editor.unsaved') },
        ]
      : (dirty || finalizePending) && locked
        ? [{ tone: 'lock', text: t('editor.lockedEpic') }]
        : dirty || planPending
          ? [{ tone: 'info', text: t('editor.unsaved') }]
          : updatedAt !== null
            ? [
                {
                  tone: 'info',
                  text: t('editor.updatedAt', { time: clock(updatedAt, i18n.language) }),
                },
              ]
            : [];
  const status: ReactNode =
    lines.length > 0 ? <EditorStatus lines={lines} /> : t('editor.noChanges');
  // A draft that could not be entered says so in the error band, with a retry for the lock.
  const lockFailed = problem === 'failed' || problem === 'running';

  return (
    <>
      <EditorShell
        idLabel={epic.id}
        returnFocusSelector={`[data-epic-label="${epic.id}"]`}
        title={t('editor.previewEpicTitle')}
        badge={locked ? <StateChip kind="draft" /> : ''}
        dirty={dirty || planPending}
        saving={saving}
        error={error ?? (lockFailed ? t('editor.saveFailed') : null)}
        onRetry={error === null && lockFailed ? retryLock : run}
        overLimit={overLimit}
        onClose={close}
        closeLabel={dirty ? undefined : t('dialog.close')}
        status={status}
        onSave={() => void run()}
        confirmOpen={pendingLeave !== null}
        actions={
          <Button type="button" disabled={saving || !canSave} onClick={() => void run()}>
            {saving ? t('dialog.saving') : t('editor.save')}
          </Button>
        }
      >
        <EditorBody
          key={version}
          limit={EPIC_DOCUMENT_LIMIT}
          title={name}
          onTitleChange={setName}
          titleLabel={t('epic.nameLabel')}
          titleInvalid={!validName}
          description={epicDocument}
          onDescriptionChange={setEpicDocument}
          bodyLabel={t('epic.documentLabel')}
          editorRef={editor}
          disabled={saving}
          asideTop={
            <>
              <div className="epic-label-row">
                <span className="editor__epic-caption">{t('epic.label')}</span>
                <span
                  className="editor__epic-chip"
                  style={{ background: color, color: epicInk(color) }}
                  data-epic-label={epic.id}
                >
                  {epic.id}
                </span>
                <EpicColorPicker color={color} disabled={saving} onChange={setColor} />
              </div>
              {renderPlan && (
                <CollapsibleSection
                  title={t('epic.planTitle')}
                  open={planOpen}
                  onToggle={() => setPlanOpen(!planOpen)}
                  icon={
                    <TagIcon aria-hidden="true" focusable="false" className="collapsible__icon" />
                  }
                >
                  {renderPlan({
                    disabled: saving,
                    onPending: onPlanPending,
                    draft: planDraft,
                    onDraftChange: onPlanDraft,
                  })}
                </CollapsibleSection>
              )}
            </>
          }
          sidebar={
            <CollapsibleSection
              title={t('epic.progressTitle')}
              count={waveRows.flat().length + unlisted.length}
              open={panel === 'progress'}
              onToggle={() => setPanel(panel === 'progress' ? 'images' : 'progress')}
              icon={
                <ListOrderedIcon
                  aria-hidden="true"
                  focusable="false"
                  className="collapsible__icon"
                />
              }
            >
              {projectId !== '' && (
                <EpicRunPanel
                  projectId={projectId}
                  epicId={epic.id}
                  renderLog={renderRunLog}
                  onOpenLog={hasRunLogAction ? requestOpenRunLog : undefined}
                />
              )}
              <EpicProgressList
                waves={waveRows}
                unlisted={unlisted}
                disabled={saving}
                onChange={changeWaves}
                onOpenTask={requestOpenTask}
                renderTask={renderTask}
              />
            </CollapsibleSection>
          }
          attachmentsOpen={panel === 'images'}
          onAttachmentsOpenChange={(open) => setPanel(open ? 'images' : 'progress')}
          attachmentNotice={attachmentState.error}
          attachments={attachmentState.attachments}
          onFiles={attachmentState.addFiles}
          onRemoveAttachment={removeAttachment}
        />
      </EditorShell>
      <DiscardConfirm
        open={pendingLeave !== null}
        onOpenChange={(open) => {
          if (!open) setPendingLeave(null);
        }}
        onKeep={() => setPendingLeave(null)}
        onDiscard={() => {
          const target = pendingLeave;
          setPendingLeave(null);
          if (target !== null) discardAndLeave(target);
        }}
        keepLabel={t('editor.backToEdit')}
        discardLabel={t('editor.discardAndMove')}
      />
    </>
  );
}
