import { ImageIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { CardState, PickerTask } from './pickerTasks';

/** The label of the choice in effect, or `null` when the card's state offers none. */
export function choiceKeyOf(
  task: PickerTask | null,
  state: CardState | null,
  second: boolean,
): string | null {
  if (!task) return second ? 'askAi.choiceImplement' : 'askAi.choicePlanOnly';
  if (state === 'running') return second ? 'askAi.choiceStop' : 'askAi.choiceNote';
  if (state === 'awaitingAnswer') return second ? 'askAi.choiceWithdraw' : 'askAi.choiceAnswer';
  return null;
}

/**
 * The one line the phone sheet shows above its toolbar while the person types: the chosen card, the
 * choice in effect, and how many images are attached. It stands in for the preview and the
 * thumbnails so the text field gets their height; they come back when the field loses the focus.
 */
export function FoldedSummary({
  task,
  choiceKey,
  imageCount,
}: {
  task: PickerTask | null;
  choiceKey: string | null;
  imageCount: number;
}) {
  const { t } = useTranslation();
  return (
    <p className="ask-ai__folded">
      {task && (
        <span className="ask-ai__folded-card">
          <span className="ask-target__id">#{task.id}</span> {task.title}
        </span>
      )}
      {choiceKey && <span className="ask-ai__folded-choice">{t(choiceKey)}</span>}
      {imageCount > 0 && (
        <span className="ask-ai__folded-images">
          <ImageIcon aria-hidden="true" />
          {t('askAi.imageCount', { count: imageCount })}
        </span>
      )}
    </p>
  );
}
