import { createContext, type ReactNode, useCallback, useContext, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { switchModal } from '@/shared/lib/modals/modalSwitch';
import { ChoiceSurface } from '@/shared/ui/choice-surface';
import { TransientNotice } from '@/shared/ui/transient-notice/TransientNotice';
import { PlannedVersionChangedError, type VersionChoice } from '../api/versions';
import { usePlanProject } from './PlanContext';
import { choiceOf, planOptions, savedKey } from './PlannedVersionPicker';

/** What the sheet changes: the planned version a card shows, and how to save another one. */
export interface PlanSheetRequest {
  /** The planned version the card shows; `null` when none. */
  planned: string | null;
  /**
   * Saves the choice over the value shown (`expected`). Rejects with `PlannedVersionChangedError`
   * when the task has another planned version now.
   */
  onSave: (choice: VersionChoice, expected: string | null) => Promise<unknown>;
}

type OpenPlanSheet = (request: PlanSheetRequest) => void;

const PlanSheetContext = createContext<OpenPlanSheet | null>(null);

/** Opens the planned-version sheet of the nearest host, or `null` outside one. */
export function useOpenPlanSheet(): OpenPlanSheet | null {
  return useContext(PlanSheetContext);
}

/**
 * Hosts the phone's planned-version sheet above the card detail that opens it. Opening the sheet
 * closes any open modal or drawer, the card detail sheet included, so only the choice is on screen;
 * closing the sheet never reopens the detail. The save goes on after the detail has closed, and its
 * failure, or a newer value saved elsewhere, is reported in a notice.
 */
export function PlanSheetHost({ children }: { children: ReactNode }) {
  const { t } = useTranslation();
  const project = usePlanProject();
  const [request, setRequest] = useState<PlanSheetRequest | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const dismissNotice = useCallback(() => setNotice(null), []);

  const open = useCallback<OpenPlanSheet>((next) => {
    switchModal(() => setRequest(next));
  }, []);

  const choose = async (shown: PlanSheetRequest, key: string) => {
    setRequest(null);
    if (key === savedKey(shown.planned)) return;
    setNotice(null);
    try {
      await shown.onSave(choiceOf(key), shown.planned);
    } catch (cause) {
      setNotice(
        cause instanceof PlannedVersionChangedError
          ? cause.current === null
            ? t('versions.detail.pickConflictNone')
            : t('versions.detail.pickConflict', { version: cause.current })
          : t('versions.detail.failed'),
      );
    }
  };

  return (
    <PlanSheetContext.Provider value={open}>
      {children}
      {request !== null && project !== null && (
        <ChoiceSurface
          kind="sheet"
          title={t('versions.detail.title')}
          closeLabel={t('dialog.close')}
          value={savedKey(request.planned)}
          options={planOptions(project.versions, project.release, request.planned, t)}
          onChoose={(key) => void choose(request, key)}
          onClose={() => setRequest(null)}
        />
      )}
      <TransientNotice message={notice} onDismiss={dismissNotice} />
    </PlanSheetContext.Provider>
  );
}
