import { preloadable } from '@/shared/lib/lazy/preloadable';

/** The docs dialog loads when it is first opened. */
export const docsDialog = preloadable(() =>
  import('./ui/DocsDialogContainer').then((module) => module.DocsDialogContainer),
);
