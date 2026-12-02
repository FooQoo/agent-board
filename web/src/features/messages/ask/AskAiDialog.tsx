import { type MutableRefObject, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useExclusiveModal } from '../../../shared/lib/modals/useExclusiveModal';
import { isTouchScreen } from '../../../shared/lib/viewport/isTouchScreen';
import { Surface } from '../../../shared/ui/surface/Surface';
import { Textarea } from '../../../shared/ui/textarea';
import { DiscardConfirm } from '../../../shared/ui/editor/DiscardConfirm';
import { attachmentNoticeText } from '../../../shared/ui/editor/AttachmentPanel';
import type { EditorAttachment } from '../../../shared/ui/editor/attachmentTypes';
import { useAttachmentState } from '../../../shared/ui/editor/useAttachmentState';
import { AskAiToolbar } from './AskAiToolbar';
import { choiceKeyOf, FoldedSummary } from './FoldedSummary';
import { ImplementChoice } from './ImplementChoice';
import { PlanAgentChoice, PlanAgentMissing } from './PlanAgentChoice';
import { usePlanAgent } from './usePlanAgent';
import type { Agent } from '../../../shared/api/agents';
import { PickTarget } from './PickTarget';
import { TargetChoices } from './TargetChoices';
import type { CardState, PickerTask } from './pickerTasks';
import { TargetPreview } from './TargetPreview';
import { useTarget } from './useTarget';
import './ask-ai.css';
import { REQUEST_LIMIT } from './sendRequest';

export interface AskAiInput {
  text: string;
  attachments: EditorAttachment[];
  targetTaskId?: number;
  ifAwaiting?: 'withdraw';
  stop?: true;
  implement?: true;
  agentId?: string;
}

function sendLabelOf(state: CardState | null, second: boolean, t: (key: string) => string) {
  if (state === 'running' && second) return t('askAi.submitStop');
  if (state === 'awaitingAnswer' && !second) return t('askAi.submitAnswer');
  return undefined;
}

const PICTURES_ALLOWED = import.meta.env.MODE !== 'demo';

<<<<<<< HEAD
/** The "Ask AI" composer: modal on the board, bottom sheet on a phone. */
=======
/**
 * The "Ask AI" composer, laid out like a chat input: only the title on top, a plain text field that
 * fills the height, and a toolbar at the bottom with "Image", "Card", the planning agent and "Send
 * request" and the attached thumbnails just above it. The person picks one card or none; one line above the toolbar
 * says what a send will do. It has no epic selector, because a request is linked to no epic. It is
 * a modal on the board and a bottom sheet on a phone. In the sheet, while the keyboard is up, the
 * card, its choices and the thumbnails fold into one line so the field keeps room to type.
 */
>>>>>>> origin/main
export function AskAiDialog({
  kind = 'dialog',
  onClose,
  onSubmit,
  onSavingChange,
  initialText = '',
  closeGuard,
  tasks = [],
  loadQuestion,
  loadAgents,
  exclusive = true,
}: {
  kind?: 'dialog' | 'sheet';
  onClose: () => void;
  onSubmit: (input: AskAiInput) => Promise<void>;
  onSavingChange?: (saving: boolean) => void;
  initialText?: string;
  closeGuard?: MutableRefObject<((after: () => void) => void) | null>;
  tasks?: readonly PickerTask[];
  loadQuestion?: (questionId: string) => Promise<string>;
  loadAgents?: () => Promise<Agent[]>;
  exclusive?: boolean;
}) {
  const { t } = useTranslation();
  const [opener] = useState(() => document.activeElement);
  const field = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useState(initialText);
  const [error, setError] = useState('');
  const [saving, setSaving] = useState(false);
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const [implement, setImplement] = useState(false);
  const card = useTarget(tasks, loadQuestion);
  const planner = usePlanAgent(loadAgents);
  // A request with no card waits for an agent that can plan it; a note goes to its card's agent.
  const sendable = card.sendable && (card.target !== null || planner.ready);
  const images = useAttachmentState({ resolveStoredUrl: () => '' });
  const addImages = (files: File[]) => {
    if (!PICTURES_ALLOWED) return;
    const pictures = files.filter((file) => file.type.startsWith('image/'));
    if (pictures.length > 0) images.addFiles(pictures);
  };
  // On a screen with a keyboard the text field is ready to type in; a touch screen would raise its
  // keyboard over the dialog.
  useEffect(() => {
    if (isTouchScreen()) return;
    const frame = requestAnimationFrame(() => {
      // Someone who already pressed a control of the form keeps the focus there; taking it back would
      // close a picker that has just opened.
      const active = document.activeElement;
      if (
        active instanceof HTMLElement &&
        active.closest('[role="dialog"]') !== active &&
        active !== document.body
      )
        return;
      field.current?.focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(frame);
  }, []);
  const validate = (): string | null => {
    if (text.trim() === '') return t('askAi.required');
    if ([...text.trim()].length > REQUEST_LIMIT) return t('askAi.tooLong', { max: REQUEST_LIMIT });
    if (!card.sendable) return t('askAi.targetDone');
    if (!sendable) return t('askAi.agentChoose');
    return null;
  };
  const submit = async () => {
    if (saving) return;
    const invalid = validate();
    if (invalid !== null) {
      setError(invalid);
      return;
    }
    setError('');
    setSaving(true);
    onSavingChange?.(true);
    try {
      await onSubmit({
        text: text.trim(),
        attachments: images.attachments,
        ...(card.target ? { targetTaskId: card.target.id } : {}),
        ...(card.second && card.state === 'awaitingAnswer'
          ? { ifAwaiting: 'withdraw' as const }
          : {}),
        ...(card.second && card.state === 'running' ? { stop: true as const } : {}),
        ...(!card.target && implement ? { implement: true as const } : {}),
        ...(!card.target && planner.agentId ? { agentId: planner.agentId } : {}),
      });
      onClose();
    } catch (cause) {
      // Keep the server's reason visible so a refused request can be fixed; a network failure gets
      // the localized message. The text and the images stay.
      onSavingChange?.(false);
      setError(cause instanceof Error && cause.message ? cause.message : t('askAi.sendFailed'));
    } finally {
      setSaving(false);
    }
  };
  const dirty = text.trim() !== '' || images.attachments.length > 0;
  // Closing with something entered asks first; an empty composer closes at once.
  const afterClose = useRef<(() => void) | null>(null);
  const requestClose = (after?: () => void) => {
    if (saving) return;
    afterClose.current = after ?? null;
    if (dirty) {
      setConfirmDiscard(true);
      return;
    }
    onClose();
    after?.();
  };
  useEffect(() => {
    if (!closeGuard) return;
    closeGuard.current = (after) => requestClose(after);
    return () => {
      closeGuard.current = null;
    };
  });
  useExclusiveModal(exclusive, {
    requestClose: (after) => requestClose(after),
    getBoardFocus: () => (opener instanceof HTMLElement ? opener : null),
  });
  const notice = images.error ? attachmentNoticeText(images.error, t) : '';
  const folded =
    kind === 'sheet' ? (
      <FoldedSummary
        task={card.target}
        state={card.state}
        question={card.question}
        choiceKey={choiceKeyOf(card.target, card.state, card.target ? card.second : implement)}
        imageCount={images.attachments.length}
      />
    ) : undefined;
  const preview = (
    <TargetPreview
      task={card.target}
      question={card.question}
      second={card.target ? card.second : implement}
      disabled={saving}
      onClear={card.clear}
    >
      {!card.target && (
        <>
          <ImplementChoice implement={implement} disabled={saving} onChange={setImplement} />
          <PlanAgentMissing state={planner.state} chosen={planner.chosen} />
        </>
      )}
      <TargetChoices
        state={card.state}
        second={card.second}
        disabled={saving}
        onChange={card.setSecond}
      />
    </TargetPreview>
  );
  const pick =
    tasks.length > 0 ? (
      <PickTarget
        kind={kind}
        tasks={tasks}
        picked={card.target?.id ?? null}
        disabled={saving}
        onPick={card.pick}
      />
    ) : undefined;
  const agent = card.target ? undefined : (
    <PlanAgentChoice
      state={planner.state}
      chosen={planner.chosen}
      disabled={saving}
      onChange={planner.setChosen}
    />
  );
  return (
    <>
      {!confirmDiscard && (
        <Surface
          kind={kind}
          exclusive={false}
          restoreToBoard={exclusive}
          dismissible={!saving}
          title={t('askAi.title')}
          closeLabel={t('dialog.close')}
          onClose={() => requestClose()}
          className={`ask-ai ask-ai--${kind}`}
          returnFocusTo={() => (opener instanceof HTMLElement ? opener : null)}
          footer={
            <AskAiToolbar
              images={images.attachments}
              error={error || notice}
              saving={saving}
              canSend={dirty && sendable}
              sendLabel={sendLabelOf(card.state, card.second, t)}
              folded={folded}
              preview={preview}
              canAddImages={PICTURES_ALLOWED}
              onFiles={addImages}
              onRemove={images.remove}
              onSend={() => void submit()}
              pick={pick}
              agent={agent}
            />
          }
        >
          <div
            role="region"
            aria-label={t('askAi.title')}
            className="ask-ai__body"
            onDragOver={(event) => {
              if (event.dataTransfer.types.includes('Files')) event.preventDefault();
            }}
            onDrop={(event) => {
              if (event.dataTransfer.files.length === 0) return;
              event.preventDefault();
              addImages(Array.from(event.dataTransfer.files));
            }}
          >
            <Textarea
              ref={field}
              className="ask-ai__input"
              aria-label={t('askAi.prompt')}
              placeholder={t('askAi.prompt')}
              value={text}
              readOnly={saving}
              onChange={(event) => setText(event.target.value)}
              onPaste={(event) => {
                const files = Array.from(event.clipboardData.files);
                if (!files.some((file) => file.type.startsWith('image/'))) return;
                event.preventDefault();
                addImages(files);
              }}
            />
          </div>
        </Surface>
      )}
      <DiscardConfirm
        kind={kind}
        open={confirmDiscard}
        onOpenChange={(next) => {
          if (!next) afterClose.current = null;
          setConfirmDiscard(next);
        }}
        onKeep={() => {
          afterClose.current = null;
          setConfirmDiscard(false);
        }}
        onDiscard={() => {
          setConfirmDiscard(false);
          onClose();
          const next = afterClose.current;
          afterClose.current = null;
          next?.();
        }}
      />
    </>
  );
}
