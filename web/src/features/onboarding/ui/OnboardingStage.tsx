import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Dialog, DialogContent } from '@/shared/ui/dialog';
import { Spotlight, type SpotlightRect } from '@/shared/ui/spotlight/Spotlight';
import { STAGE_DIALOG_CLASS } from './dialog-classes';
import './onboarding.css';

/** Escape in a text field leaves the field alone, so an answer being typed is not lost. */
function isTextField(target: EventTarget | null): boolean {
  return target instanceof HTMLTextAreaElement || target instanceof HTMLInputElement;
}

/**
 * The guide's modal stage. It is a shared Dialog with a transparent overlay: the dimming comes from
 * the spotlight, so the stage can frame a region and still leave the region's content interactive.
 * Radix keeps focus inside the stage and makes the board behind it inert. The guide panel takes the
 * initial focus, so the stage does not focus its first control.
 */
export function OnboardingStage({
  target,
  renderTarget,
  guide,
  onExit,
  overDialog = false,
}: {
  /**
   * A dialog of the step (the request box or the answer form) is open on the PC: the stage rises
   * above it so the panel stays in view, and passes every other click to the dialog.
   */
  overDialog?: boolean;
  /** The region to frame, in stage pixels; null leaves the whole stage without a frame. */
  target: SpotlightRect | null;
  /** The live cards or answer form, rendered inside the frame by the app. */
  renderTarget?: ReactNode;
  guide: ReactNode;
  onExit: () => void;
}) {
  const { t } = useTranslation();
  return (
    <Dialog open>
      <DialogContent
        showCloseButton={false}
        overlayClassName="onboarding-overlay--stage"
        className={`onboarding-dialog ${overDialog ? 'onboarding-dialog--over-dialog ' : ''}${STAGE_DIALOG_CLASS}`}
        aria-label={t('onboarding.guide.label')}
        onOpenAutoFocus={(event) => event.preventDefault()}
        onEscapeKeyDown={(event) => {
          event.preventDefault();
          if (!isTextField(event.target)) onExit();
        }}
        onPointerDownOutside={(event) => event.preventDefault()}
        onInteractOutside={(event) => event.preventDefault()}
      >
        {target ? <Spotlight target={target}>{renderTarget}</Spotlight> : null}
        {guide}
      </DialogContent>
    </Dialog>
  );
}
