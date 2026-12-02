import { useCompactViewport } from '../shared/lib/viewport/useNarrowViewport';
import type { AppControllerModel } from './contracts';

/**
 * Whether the detail panel is left out of the PC layout. On a tablet or in a narrow window an empty
 * panel would take 280 to 360px of the board and push the Doing and Done lanes out of view, so it is
 * shown only while a card, an epic or an archived task is open.
 */
export function useEmptyDetailHidden(model: AppControllerModel): boolean {
  const compact = useCompactViewport();
  const { epicsVisible, archiveVisible, selectedEpic, archivedSelected, selected } = model;
  const nothingOpen = epicsVisible
    ? selectedEpic === null
    : archiveVisible
      ? archivedSelected === null
      : selected === null;
  return compact && model.view === 'board' && nothingOpen;
}
