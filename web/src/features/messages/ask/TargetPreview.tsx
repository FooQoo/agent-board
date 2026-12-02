import { XIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { CardStatus } from './CardStatus';
import { type CardState, cardStateOf, type PickerTask } from './pickerTasks';
import './target.css';

/** The dictionary key of the one line that says what a send will do. */
export function previewKey(state: CardState | null, second = false): string {
  switch (state) {
    case null:
      return second ? 'askAi.previewImplement' : 'askAi.previewPlan';
    case 'backlog':
    case 'todo':
      return 'askAi.previewQueued';
    case 'running':
      return second ? 'askAi.previewStop' : 'askAi.previewRunning';
    case 'awaitingAnswer':
      return second ? 'askAi.previewWithdraw' : 'askAi.previewAnswer';
    case 'done':
      return 'askAi.targetDone';
    default:
      return 'askAi.previewResume';
  }
}

/**
 * What the footer shows above the toolbar. With no card it is the preview line alone; with one it is
 * the card (number, title, avatar, status, remove), the open question of an Awaiting-answer card, any
 * `choices` the state offers, and then the preview line.
 */
export function TargetPreview({
  task,
  question,
  second = false,
  disabled,
  onClear,
  side,
  children,
}: {
  task: PickerTask | null;
  /** The text of the open question an Awaiting-answer card waits on; `null` while it is not known. */
  question: string | null;
  /** The second choice is picked (stop, withdraw, or go on to implementation); the preview line follows it. */
  second?: boolean;
  disabled?: boolean;
  onClear: () => void;
  /** A small part at the right of the preview line of a request with no card: its agent. */
  side?: ReactNode;
  /** The choices on offer, drawn between the question and the preview line. */
  children?: ReactNode;
}) {
  const { t } = useTranslation();
  const state = task ? cardStateOf(task) : null;
  const text = t(previewKey(state, second));
  if (!task)
    return (
      <div className="ask-target__plain">
        {children}
        <div className="ask-target__line">
          <p className="ask-target__preview">{text}</p>
          {side}
        </div>
      </div>
    );
  return (
    <div className="ask-target__chosen">
      <div className="ask-target__chosen-row">
        <span className="ask-target__id">#{task.id}</span>
        <span className="ask-target__title ask-target__title--grow">{task.title}</span>
        <span className="ask-target__meta ask-target__meta--nowrap">
          <CardStatus task={task} />
        </span>
        <Button
          type="button"
          variant="ghost"
          size="l"
          iconOnly
          disabled={disabled}
          aria-label={t('askAi.targetClear')}
          onClick={onClear}
        >
          <XIcon aria-hidden="true" />
        </Button>
      </div>
      {state === 'awaitingAnswer' && question !== null && (
        <p className="ask-target__question">
          <strong>{t('askAi.question')}</strong>
          {question}
        </p>
      )}
      {children}
      <p className="ask-target__preview">{text}</p>
    </div>
  );
}
