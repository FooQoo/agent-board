import type { DecisionAnswerView } from '../../answer/decisionAnswerView';
import { MAX_ANSWER_TEXT } from './messages';

/** What the answer fields show of an answer being written. */
export function answerView(state: {
  choiceId: string | null;
  text: string;
  busy: boolean;
  sendable: boolean;
  hasImages: boolean;
}): DecisionAnswerView {
  const { choiceId, text, busy } = state;
  return {
    choiceId,
    text,
    phase: busy ? 'sending' : 'editing',
    notice: null,
    failure: null,
    tooLong: [...text].length > MAX_ANSWER_TEXT,
    sendable: state.sendable,
    disabled: busy,
    hasInput: choiceId !== null || text.trim() !== '' || state.hasImages,
  };
}
