import { BotIcon, ImageIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { CardState, PickerTask } from './pickerTasks';

/**
 * The label of the choice in effect, the reason a Done card cannot be sent to, or `null` when the
 * card's state offers no choice.
 */
export function choiceKeyOf(
  task: PickerTask | null,
  state: CardState | null,
  second: boolean,
): string | null {
  if (!task) return second ? 'askAi.choiceImplement' : 'askAi.choicePlanOnly';
  if (state === 'running') return second ? 'askAi.choiceStop' : 'askAi.choiceNote';
  if (state === 'awaitingAnswer') return second ? 'askAi.choiceWithdraw' : 'askAi.choiceAnswer';
  if (state === 'done') return 'askAi.targetDone';
  return null;
}

/**
 * What the phone sheet shows above its toolbar while the person types: the open question of an
 * Awaiting-answer card (clamped, because it is what they are answering), then one line with the
 * chosen card, the choice in effect (or why a Done card cannot be sent to), and how many images are
 * attached. It stands in for the preview and the thumbnails so the text field gets their height;
 * they come back when the field loses the focus.
 */
export function FoldedSummary({
  task,
  state,
  question,
  choiceKey,
  imageCount,
  agentName = null,
}: {
  task: PickerTask | null;
  state: CardState | null;
  /** The text of the open question an Awaiting-answer card waits on; `null` while it is not known. */
  question: string | null;
  choiceKey: string | null;
  imageCount: number;
  /** The agent that plans a request with no card, when the menu holds one. */
  agentName?: string | null;
}) {
  const { t } = useTranslation();
  return (
    <div className="ask-ai__folded">
      {state === 'awaitingAnswer' && question !== null && (
        <p className="ask-ai__folded-question">
          <strong>{t('askAi.question')}</strong> {question}
        </p>
      )}
      <p className="ask-ai__folded-line">
        {task && (
          <span className="ask-ai__folded-card">
            <span className="ask-target__id">#{task.id}</span> {task.title}
          </span>
        )}
        {choiceKey && (
          <span
            className={
              state === 'done'
                ? 'ask-ai__folded-choice ask-ai__folded-choice--blocked'
                : 'ask-ai__folded-choice'
            }
          >
            {t(choiceKey)}
          </span>
        )}
        {agentName && (
          <span className="ask-ai__folded-agent">
            <BotIcon aria-hidden="true" />
            {agentName}
          </span>
        )}
        {imageCount > 0 && (
          <span className="ask-ai__folded-images">
            <ImageIcon aria-hidden="true" />
            {t('askAi.imageCount', { count: imageCount })}
          </span>
        )}
      </p>
    </div>
  );
}
