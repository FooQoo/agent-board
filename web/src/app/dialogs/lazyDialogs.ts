import { docsDialog } from '@/features/docs';
import { preloadable } from '../../shared/lib/lazy/preloadable';
import { preloadDocumentBlocks, preloadDetailSection } from '@/features/tasks';
import { preloadDecisionQuestion } from '@/features/messages';

/**
 * The board's card and epic dialogs, with the editor shell, attachments and condition
 * editor they use, load after the board is shown (see `preloadable`).
 */
export const actionDialog = preloadable(() =>
  import('./ActionDialog').then((module) => module.ActionDialog),
);

export { docsDialog };

/**
 * Fetches the dialogs and the Markdown renderer once the board is shown; a failed fetch is tried
 * again when one of them is first rendered.
 */
export function preloadBoardCode(): void {
  for (const preload of [
    actionDialog.preload,
    preloadDecisionQuestion,
    preloadDocumentBlocks,
    preloadDetailSection,
  ])
    preload().catch(() => {});
}
