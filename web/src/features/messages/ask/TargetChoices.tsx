import { useTranslation } from 'react-i18next';
import { ChoiceCells } from './ChoiceCells';
import type { CardState } from './pickerTasks';

/**
 * The two ways to send to a card in a state that offers a choice: a Running card takes a note or is
 * stopped; an Awaiting-answer card gets an answer, or the question is withdrawn and the text goes
 * as a different request. Both cells have the same size, and the picked one is told apart by its
 * frame. Other states offer no choice, so nothing is drawn.
 */
export function TargetChoices({
  state,
  second,
  disabled,
  onChange,
}: {
  state: CardState | null;
  second: boolean;
  disabled?: boolean;
  onChange: (second: boolean) => void;
}) {
  const { t } = useTranslation();
  if (state !== 'running' && state !== 'awaitingAnswer') return null;
  const labels =
    state === 'running'
      ? ([t('askAi.choiceNote'), t('askAi.choiceStop')] as const)
      : ([t('askAi.choiceAnswer'), t('askAi.choiceWithdraw')] as const);
  return (
    <ChoiceCells
      label={t('askAi.choiceLabel')}
      labels={labels}
      second={second}
      disabled={disabled}
      onChange={onChange}
    />
  );
}
