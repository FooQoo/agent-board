import type { ComponentProps } from 'react';
import { DecisionAnswerFields } from '../answer/DecisionAnswerFields';

/**
 * The right-hand column of an opened question: the answer fields, with what an approval request
 * needs said above them. A refusal of the write is shown under them.
 */
export function AnswerColumn({
  hint,
  fields,
  error,
}: {
  /** What approving does; only an approval request has one. */
  hint: string | null;
  fields: ComponentProps<typeof DecisionAnswerFields>;
  error: string | null;
}) {
  return (
    <div className="decision-panel__answer">
      {hint !== null && <p className="approval-hint">{hint}</p>}
      <DecisionAnswerFields {...fields} />
      {error !== null && (
        <p className="message-detail__error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
