import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { RadioGroup, RadioGroupItem } from '@/shared/ui/radio-group';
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
  const name = useId();
  if (state !== 'running' && state !== 'awaitingAnswer') return null;
  const labels =
    state === 'running'
      ? [t('askAi.choiceNote'), t('askAi.choiceStop')]
      : [t('askAi.choiceAnswer'), t('askAi.choiceWithdraw')];
  return (
    <RadioGroup
      className="ask-target__choices"
      aria-label={t('askAi.choiceLabel')}
      value={second ? 'second' : 'first'}
      disabled={disabled}
      onValueChange={(value) => onChange(value === 'second')}
    >
      {(['first', 'second'] as const).map((value, index) => (
        <label
          key={value}
          htmlFor={`${name}-${value}`}
          className="ask-target__choice"
          data-checked={(value === 'second') === second}
        >
          <RadioGroupItem value={value} id={`${name}-${value}`} />
          {labels[index]}
        </label>
      ))}
    </RadioGroup>
  );
}
