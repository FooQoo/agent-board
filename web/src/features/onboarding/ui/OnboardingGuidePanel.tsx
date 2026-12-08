import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { Badge } from '@/shared/ui/badge';
import { Button } from '@/shared/ui/button';
import type { OnboardingGuidePanelProps } from '../model/viewContracts';
import { LinkButton } from '@/shared/ui/row-button';
import './onboarding.css';

/**
 * One explanation of the guide, anchored under the spotlight. The panel is not a dialog: the stage
 * around it is, so Escape is handled once, by the stage.
 */
export function OnboardingGuidePanel({
  index,
  total,
  title,
  body,
  hint,
  waitingBadge,
  actionLabel,
  actionDisabled = false,
  onAction,
  onExit,
  compact = false,
}: OnboardingGuidePanelProps) {
  const { t } = useTranslation();
  const panelRef = useRef<HTMLElement>(null);
  const actionRef = useRef<HTMLButtonElement>(null);
  // Keyboard focus follows the guide: once a step is ready, focus moves to its action, so Tab starts there.
  useEffect(() => {
    const target = actionRef.current && !actionDisabled ? actionRef.current : panelRef.current;
    target?.focus();
  }, [actionDisabled]);
  return (
    <section
      ref={panelRef}
      tabIndex={-1}
      className={compact ? 'onboarding-panel onboarding-panel--compact' : 'onboarding-panel'}
      aria-live="polite"
    >
      <div className="onboarding-panel__head">
        <span className="onboarding-panel__step">
          {t('onboarding.guide.step', { current: index, total })}
        </span>
        <LinkButton type="button" className="onboarding-panel__exit" onClick={onExit}>
          {t('onboarding.guide.exit')}
        </LinkButton>
      </div>
      {compact ? null : (
        <>
          <h2 className="onboarding-panel__title">{title}</h2>
          <p className="onboarding-panel__body">{body}</p>
        </>
      )}
      {/* The strip keeps one line: the open sheet is the step's action, so it offers none of its own. */}
      <div
        className={
          waitingBadge || compact
            ? 'onboarding-panel__foot'
            : 'onboarding-panel__foot onboarding-panel__foot--action'
        }
      >
        <span className="onboarding-panel__hint">{hint}</span>
        {waitingBadge ? (
          <Badge variant="pending" className="onboarding-panel__badge">
            {waitingBadge}
          </Badge>
        ) : compact ? null : (
          <Button ref={actionRef} size="m" disabled={actionDisabled} onClick={onAction}>
            {actionLabel}
          </Button>
        )}
      </div>
    </section>
  );
}
