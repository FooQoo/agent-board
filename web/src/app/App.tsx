import { lazy, Suspense } from 'react';
import { AppDialogs } from './AppDialogs';
import { useAppActions } from './useAppActions';
import { useAppController } from './useAppController';
import type { AppInitial } from './contracts';
import { PcDataProvider } from './data/PcData';
import { TransientNotice } from '../shared/ui/transient-notice/TransientNotice';
import { StalePageNotice } from '../shared/ui/stale-page-notice/StalePageNotice';
import { NARROW_VIEWPORT_QUERY, useNarrowViewport } from '../shared/lib/viewport/useNarrowViewport';
import { preloadable } from '../shared/lib/lazy/preloadable';
import { NotificationDialogHost } from './notificationSlot';

/** The phone layout loads when the window is first narrow, so the PC board's first load stays as it was. */
const MobileBoard = lazy(() => import('./mobile/MobileBoard'));

/**
 * The PC board is split out too, so a phone never downloads it (its drag and drop included). A wide
 * window starts fetching it as soon as this module runs, alongside the first render.
 */
export const boardWorkspace = preloadable(() =>
  import('./BoardWorkspace').then((module) => module.BoardWorkspace),
);
if (typeof window.matchMedia !== 'function' || !window.matchMedia(NARROW_VIEWPORT_QUERY).matches)
  void boardWorkspace.preload();

export interface AppProps {
  /** Mock mode only: initial UI state taken from the page URL (see `src/mock.ts`). */
  initial?: AppInitial;
}

/** Connects the project session to the workspace and its lazily loaded dialogs. */
export function App({ initial }: AppProps) {
  return (
    <PcDataProvider>
      <AppScreen initial={initial} />
    </PcDataProvider>
  );
}

/**
 * One controller serves both layouts: the active project and the connection stay
 * above the width switch, so a change of width keeps them. Below 768px the phone screen replaces
 * the PC board; the dialogs stay, so a form left open is not lost.
 */
function AppScreen({ initial }: AppProps) {
  const model = useAppController(initial);
  const actions = useAppActions(model);
  const narrow = useNarrowViewport();

  return (
    <div className="app" data-layout={narrow ? 'mobile' : 'desktop'}>
      {narrow ? (
        <>
          {model.stalePage ? <StalePageNotice /> : null}
          <Suspense fallback={null}>
            <MobileBoard model={model} actions={actions.workspace} />
          </Suspense>
        </>
      ) : (
        <Suspense fallback={null}>
          <boardWorkspace.Component model={model} actions={actions.workspace} />
        </Suspense>
      )}
      {/* Above the width switch: a dialog left open becomes a sheet when the window narrows. */}
      <NotificationDialogHost />
      <TransientNotice message={actions.moveNotice} onDismiss={actions.dismissMoveNotice} />
      <TransientNotice
        tone="success"
        message={actions.movedNotice}
        onDismiss={actions.dismissMovedNotice}
      />
      <AppDialogs
        model={model}
        onSubmit={actions.submitDialog}
        onCloseOperation={actions.closeOperation}
        onSavingChange={actions.savingChanged}
        onOpenTask={actions.openTaskFromEpic}
        epicApi={actions.epicApiForOperation}
      />
    </div>
  );
}
