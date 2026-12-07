import { DecisionAnswerButton } from '../../../features/messages/answer/DecisionAnswerButton';

export interface CardAnswerSlotProps {
  taskId: number;
  /** Opens the answer dialog at the card's first question; the dialog lives above the board. */
  onAnswer: (taskId: number) => void;
}

/**
 * What the board puts in the card's answer slot: the card (a task feature) cannot import the message
 * screens, so the page that joins them supplies the button.
 */
export function CardAnswerSlot({ taskId, onAnswer }: CardAnswerSlotProps) {
  return <DecisionAnswerButton taskId={taskId} onClick={() => onAnswer(taskId)} />;
}
