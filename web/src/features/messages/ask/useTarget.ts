import { useEffect, useRef, useState } from 'react';
import {
  type CardState,
  cardStateOf,
  firstOpenQuestionId,
  isPickable,
  type PickerTask,
} from './pickerTasks';

/**
 * The card the request is for, or none. The card is looked up in the live list on every render, so
 * a lane or run-state change on the board shows at once; a card that left the list counts as none.
 * For a card that waits on an answer it also reads the open question's text.
 */
export function useTarget(
  tasks: readonly PickerTask[],
  loadQuestion?: (questionId: string) => Promise<string>,
) {
  const [targetId, setTargetId] = useState<number | null>(null);
  // The second choice of a state that offers two: stop the run (Running), or withdraw the question
  // and send a different request (Awaiting answer). It starts again from the first for each card.
  const [second, setSecond] = useState(false);
  const target = (targetId !== null && tasks.find((task) => task.id === targetId)) || null;
  const state: CardState | null = target ? cardStateOf(target) : null;
  const questionId = target && state === 'awaitingAnswer' ? firstOpenQuestionId(target) : null;
  const [read, setRead] = useState<{ id: string; text: string } | null>(null);
  const load = useRef(loadQuestion);
  load.current = loadQuestion;
  useEffect(() => {
    if (questionId === null || !load.current) return;
    let live = true;
    load
      .current(questionId)
      .then((text) => live && setRead({ id: questionId, text }))
      // The question is only shown for reference; the answer can still be sent without it.
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [questionId]);
  return {
    target,
    state,
    /** Whether a send to this target can go out: a Done card cannot take one. */
    sendable: target === null || isPickable(target),
    question: read !== null && read.id === questionId ? read.text : null,
    second: second && (state === 'running' || state === 'awaitingAnswer'),
    setSecond,
    pick: (task: PickerTask) => {
      setTargetId(task.id);
      setSecond(false);
    },
    clear: () => {
      setTargetId(null);
      setSecond(false);
    },
  };
}
