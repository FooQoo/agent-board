import type { ComponentProps } from 'react';
import { DecisionAnswerFields } from '../answer/DecisionAnswerFields';
import { ApprovalChoices } from './ApprovalChoices';
import type { ApprovalDecision } from './model/messages';

/**
 * The right-hand column of an opened question: the answer fields, or, for a chat asking to
 * manage the board, the two choices that decide it. A refusal of the write is shown under it.
 */
export function AnswerColumn({
  approval,
  fields,
  error,
}: {
  approval: {
    disabled: boolean;
    failed: boolean;
    onDecide: (decision: ApprovalDecision) => void;
  } | null;
  fields: ComponentProps<typeof DecisionAnswerFields>;
  error: string | null;
}) {
  return (
    <div className="decision-panel__answer">
      {approval ? <ApprovalChoices {...approval} /> : <DecisionAnswerFields {...fields} />}
      {error !== null && (
        <p className="message-detail__error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
