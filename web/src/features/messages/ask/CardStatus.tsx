import { useTranslation } from 'react-i18next';
import { AgentAvatar } from '../../../shared/ui/agent/AgentIdentity';
import { cardStateOf, type PickerTask, stateKey } from './pickerTasks';

/** The assigned agent's avatar and the card's status, as one small group. */
export function CardStatus({ task }: { task: PickerTask }) {
  const { t } = useTranslation();
  return (
    <>
      {task.assignedAgent && <AgentAvatar {...task.assignedAgent} />}
      <span>{t(stateKey(cardStateOf(task)))}</span>
    </>
  );
}
