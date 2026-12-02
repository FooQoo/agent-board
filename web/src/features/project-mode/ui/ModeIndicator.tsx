import { MoonIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { ProjectMode } from '../model';
import { formatUntil } from '../time';
import { useProjectMode } from '../store';
import './mode.css';

/**
 * The chip the header shows for a project's mode. The sleep mark is always there: normal while the
 * project sleeps, dimmed (not interactive) otherwise.
 */
export function ModeIndicatorView({ mode }: { mode: ProjectMode | null }) {
  const { t, i18n } = useTranslation();
  if (!mode) return null;
  if (mode.mode !== 'sleep') {
    const title = t('mode.sleepOffTitle');
    return (
      <span
        className="mode-indicator mode-indicator--off"
        role="img"
        aria-disabled="true"
        aria-label={title}
        title={title}
      >
        <MoonIcon aria-hidden="true" />
        <span className="mode-indicator__word">{t('mode.sleep')}</span>
      </span>
    );
  }
  return (
    <span className="mode-indicator" role="status" title={t('mode.indicatorTitle')}>
      <MoonIcon aria-hidden="true" />
      <span className="mode-indicator__word">{t('mode.sleep')}</span>
      {mode.modeSource === 'schedule' && mode.until ? (
        <span className="mode-indicator__detail">
          {t('mode.until', { time: formatUntil(mode.until, i18n.language) })}
        </span>
      ) : null}
      {mode.heldCount > 0 ? (
        <span
          className="mode-indicator__held"
          title={t('mode.heldTitle', { count: mode.heldCount })}
        >
          {t('mode.held', { count: mode.heldCount })}
        </span>
      ) : null}
      {mode.heldCount > 0 ? (
        // The phone's top bar shows the count alone; the sentence above stays for screen readers.
        <span className="mode-indicator__count" aria-hidden="true">
          {mode.heldCount}
        </span>
      ) : null}
      <span className="visually-hidden">{t('mode.indicatorTitle')}</span>
    </span>
  );
}

/** The indicator of one project, kept current by the board's `mode` events. */
export function ModeIndicator({ projectId }: { projectId: string | null }) {
  const mode = useProjectMode(projectId);
  return <ModeIndicatorView mode={mode} />;
}
