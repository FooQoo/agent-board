import { useTranslation } from 'react-i18next';
import { ChoiceCells } from './ChoiceCells';

/**
 * The two ways to send a request that names no card: planning only (the default), or going on to
 * implementation, where a small request becomes one card that the board starts. Drawn with the same
 * cells as the choices of a card, so the two have the same size.
 */
export function ImplementChoice({
  implement,
  disabled,
  onChange,
}: {
  implement: boolean;
  disabled?: boolean;
  onChange: (implement: boolean) => void;
}) {
  const { t } = useTranslation();
  return (
    <ChoiceCells
      label={t('askAi.implementLabel')}
      labels={[t('askAi.choicePlanOnly'), t('askAi.choiceImplement')]}
      second={implement}
      disabled={disabled}
      onChange={onChange}
    />
  );
}
