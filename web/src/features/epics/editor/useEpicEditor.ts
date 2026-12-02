import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { TaskSummary, Epic } from '../../../shared/api/contracts';
import {
  useFollowLatest,
  type ChangeSubscription,
} from '../../../shared/ui/editor/useFollowLatest';
import { usePreviewLock } from '../../../shared/ui/editor/usePreviewLock';
import type { StoredAttachment } from '../../../shared/ui/editor/attachmentTypes';
import { EPIC_DOCUMENT_LIMIT, normalizeNewlines } from '../../../shared/ui/editor/limits';
import type { RichMarkdownEditorHandle } from '../../../shared/rich-editor/RichMarkdownEditor';
import { useAttachmentState } from '../../../shared/ui/editor/useAttachmentState';
import { useMultipartRequest } from '../../../shared/ui/editor/useMultipartRequest';
import type { EpicApi, EpicSaveInput } from './epicApi';
import { usePendingPlan } from '../../../shared/ui/editor/usePendingPlan';
import {
  epicSnapshot,
  nameIsValid,
  savedEpicState,
  snapshotOfEpic,
  storedOf,
  type EpicEditorPanel,
  type EpicLeaveTarget,
  STEP_KEYS,
  type EpicSaveStep,
} from './epicEditorModel';
import { normalizeWaves, unlistedOf, type Waves } from './waveModel';
import { useOverLimit } from '../../../shared/ui/editor/EditorBody';

export type { EpicLeaveTarget };

export function useEpicEditor({
  epic,
  tasks,
  api,
  projectId,
  onOpenTask,
  onOpenRunLog,
  onClose,
  onSavingChange,
  subscribe,
  load,
}: {
  epic: Epic;
  tasks: readonly TaskSummary[];
  api: EpicApi;
  projectId: string;
  onOpenTask: (taskId: number) => void;
  onOpenRunLog?: () => void;
  onClose: () => void;
  onSavingChange?: (saving: boolean) => void;
  subscribe?: ChangeSubscription;
  load?: () => Promise<Epic | null>;
}) {
  const { t } = useTranslation();
  const editor = useRef<RichMarkdownEditorHandle>(null);
  const requestId = useMultipartRequest();
  const members = tasks.filter((task) => task.epic?.id === epic.id);
  const [saved, setSaved] = useState(() => savedEpicState(epic, members));
  const [wavesState, setWaves] = useState<Waves>(() => saved.waves);
  const [panel, setPanel] = useState<EpicEditorPanel>('progress');
  const [name, setName] = useState(epic.name);
  const [color, setColor] = useState(epic.color.toUpperCase());
  const [whole, setWhole] = useState(epic.wavesError);
  const [wasDraft, setWasDraft] = useState(epic.draft !== null);
  const [version, setVersion] = useState(0);
  const [epicDocument, setEpicDocument] = useState(saved.document);
  const [removed, setRemoved] = useState<string[]>([]);
  const [pendingLeave, setPendingLeave] = useState<EpicLeaveTarget | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const busy = useRef(false);
  const epicSent = useRef(false);
  const plan = usePendingPlan();
  const somethingSaved = useRef(false);
  const attachmentState = useAttachmentState({
    initial: epic.attachments,
    resolveStoredUrl: (attachment: StoredAttachment) =>
      projectId
        ? `/api/projects/${projectId}/epics/${encodeURIComponent(epic.id)}/attachments/${encodeURIComponent(attachment.id)}`
        : '',
  });

  const localAdded = attachmentState.attachments.filter((a) => a.source === 'local');
  const imagesChanged = localAdded.length > 0 || removed.length > 0;
  const documentChanged = epicDocument !== saved.document;
  const detailsChanged = name.trim() !== saved.name || color.toUpperCase() !== saved.color;
  const waves = normalizeWaves(wavesState, members);
  const byId = new Map(members.map((task) => [task.id, task]));
  const waveRows = waves.map((wave) =>
    wave.flatMap((id) => {
      const task = byId.get(id);
      return task ? [task] : [];
    }),
  );
  const unlisted = unlistedOf(waves, members).flatMap((id) => {
    const task = byId.get(id);
    return task ? [task] : [];
  });
  const orderChanged = JSON.stringify(waves) !== JSON.stringify(saved.waves);
  const dirty = imagesChanged || documentChanged || detailsChanged || orderChanged;
  const overLimit = useOverLimit(epicDocument, EPIC_DOCUMENT_LIMIT);
  const validName = nameIsValid(name);
  const valid = validName && overLimit === null;
  const currentDocument = () => normalizeNewlines(editor.current?.markdown() ?? epicDocument);

  const snapshot = epicSnapshot({
    name,
    color,
    document: epicDocument,
    imageIds: attachmentState.attachments.map((attachment) => attachment.id),
    waves,
  });
  const lock = usePreviewLock({
    draftAtOpen: wasDraft,
    readOnly: false,
    dirty,
    snapshot,
    enter: async () => snapshotOfEpic(await api.enterDraft(), members),
    leave: () => api.leaveDraft(),
  });
  const [finalizePending, setFinalizePending] = useState(false);
  const canSave =
    valid &&
    (lock.canSave ||
      (finalizePending && lock.entered && lock.problem === null) ||
      (plan.pending && !dirty && lock.problem === null));

  const { updatedAt } = useFollowLatest<Epic>({
    subscribe,
    active: !dirty && !lock.entered && !saving,
    load: async () => {
      const latest = await load?.();
      if (latest === null || latest === undefined) return null;
      return snapshotOfEpic(latest, members) === snapshot ? null : latest;
    },
    apply: (latest) => {
      const next = savedEpicState(latest, members);
      setSaved(next);
      setName(latest.name);
      setColor(next.color);
      setEpicDocument(next.document);
      setWaves(next.waves);
      setRemoved([]);
      setWhole(latest.wavesError);
      setWasDraft(latest.draft !== null);
      attachmentState.reset(latest.attachments);
      setVersion((current) => current + 1);
    },
  });

  const stepName = (step: EpicSaveStep): string => t(STEP_KEYS[step]);

  const run = async () => {
    if (busy.current || !canSave) return;
    const savePlan = plan.save.current;
    busy.current = true;
    setSaving(true);
    setError(null);
    onSavingChange?.(true);
    let step: EpicSaveStep = 'images';
    if (dirty) epicSent.current = false;
    try {
      if (imagesChanged) {
        for (const id of removed) {
          await api.removeImage(id);
          somethingSaved.current = true;
          setRemoved((current) => current.filter((item) => item !== id));
        }
        if (localAdded.length > 0) {
          await api.addImages(localAdded, requestId({ added: localAdded.map((a) => a.id) }));
          somethingSaved.current = true;
        }
        attachmentState.reset(attachmentState.attachments.map(storedOf));
        setRemoved([]);
      }
      step = 'order';
      if (orderChanged) {
        await api.saveWaves(waves);
        somethingSaved.current = true;
        setSaved((current) => ({ ...current, waves }));
        setWaves(waves);
      }
      step = 'epic';
      const planOnly = !dirty && !wasDraft && !lock.entered && !finalizePending;
      const sentAlready = epicSent.current && !dirty && !finalizePending;
      if (!planOnly && !sentAlready && (!wasDraft || documentChanged || detailsChanged)) {
        const text = currentDocument();
        const base = { name: name.trim(), color: color.toUpperCase() };
        const input: EpicSaveInput = whole
          ? { ...base, document: text, ...(wasDraft ? {} : { draft: null }) }
          : { ...base, body: text, ...(wasDraft ? {} : { draft: null }) };
        await api.save(input);
        epicSent.current = true;
        somethingSaved.current = true;
        setSaved((current) => ({ ...current, ...base, document: text }));
        if (!wasDraft) lock.finalized();
      }
      step = 'plan';
      if (savePlan) await savePlan();
      busy.current = false;
      setSaving(false);
      setFinalizePending(false);
      onClose();
    } catch {
      busy.current = false;
      setSaving(false);
      onSavingChange?.(false);
      setFinalizePending(step === 'epic');
      const label = stepName(step);
      setError(
        somethingSaved.current
          ? t('epic.saveFailedAt', { step: label })
          : t('epic.saveFailedFirst', { step: label }),
      );
    }
  };

  const leaveThen = async (next: () => void) => {
    try {
      await lock.release();
    } catch {
      // The draft stays; "Finalize" on the epic's details lifts it.
    }
    next();
  };

  const leaveFor = (target: EpicLeaveTarget) => {
    if (saving) return;
    if (dirty || plan.pending) setPendingLeave(target);
    else discardAndLeave(target);
  };
  const discardAndLeave = (target: EpicLeaveTarget) =>
    void leaveThen(() => {
      if (target.kind === 'task') onOpenTask(target.taskId);
      else {
        onClose();
        onOpenRunLog?.();
      }
    });
  const requestOpenTask = (taskId: number) => leaveFor({ kind: 'task', taskId });
  const requestOpenRunLog = () => leaveFor({ kind: 'runLog' });
  const close = () => void leaveThen(onClose);

  const removeAttachment = (id: string) => {
    const item = attachmentState.attachments.find((attachment) => attachment.id === id);
    if (item?.source === 'stored')
      setRemoved((current) => (current.includes(id) ? current : [...current, id]));
    attachmentState.remove(id);
  };

  return {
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
    changeWaves: setWaves,
    dirty,
    overLimit,
    valid,
    canSave,
    finalizePending,
    problem: lock.problem,
    retryLock: lock.retry,
    locked: wasDraft || lock.entered,
    updatedAt,
    version,
    validName,
    saving,
    error,
    run,
    pendingLeave,
    setPendingLeave,
    requestOpenTask,
    requestOpenRunLog,
    discardAndLeave,
    close,
    attachmentState,
    removeAttachment,
    planPending: plan.pending,
    onPlanPending: plan.onPending,
    planDraft: plan.draft,
    onPlanDraft: plan.onDraftChange,
  };
}
