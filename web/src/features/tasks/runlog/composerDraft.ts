import { storageKey } from '../../../shared/brand';

/** Whether the main pointer is coarse: a phone or a tablet, where Enter is a new line. */
export function isCoarsePointer(): boolean {
  return (
    typeof window !== 'undefined' && (window.matchMedia?.('(pointer: coarse)').matches ?? false)
  );
}

const draftKey = (projectId: string, taskId: number | string) =>
  `${storageKey('runlog.draft')}.${projectId}.${taskId}`;

function store(): Storage | null {
  try {
    return window.sessionStorage;
  } catch {
    return null;
  }
}

/** The unsent text a person left in the card's composer, kept for the tab's session. */
export function readDraft(projectId: string, taskId: number | string): string {
  return store()?.getItem(draftKey(projectId, taskId)) ?? '';
}

/** Keeps the text, or forgets it when it is empty. */
export function writeDraft(projectId: string, taskId: number | string, text: string): void {
  const s = store();
  if (!s) return;
  try {
    if (text === '') s.removeItem(draftKey(projectId, taskId));
    else s.setItem(draftKey(projectId, taskId), text);
  } catch {
    // A full or blocked storage only loses the draft.
  }
}

/** The line count, as characters, at which the counter shows. */
export const COUNTER_FROM = 18_000;
