import { useTranslation } from 'react-i18next';
import { AgentAvatar } from '../../../shared/ui/agent/AgentIdentity';
import { cardStatusOf } from '../../../shared/model/cardStatus';
import type { PickerTask } from './pickerTasks';

/** The assigned agent's avatar and the card's state as the board shows it, as one small group. */
export function CardStatus({ task }: { task: PickerTask }) {
  const { t } = useTranslation();
  return (
    <>
      {task.assignedAgent && <AgentAvatar {...task.assignedAgent} />}
      <span>{t(cardStatusOf(task).labelKey)}</span>
    </>
  );
}
