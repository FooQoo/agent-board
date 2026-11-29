import type { CSSProperties, Ref } from 'react';
import { useTranslation } from 'react-i18next';
import { SettingsEntryRow } from '@/shared/ui/settings-entry-row';
import type { Theme } from '../../../shared/theme';
import { themeValue } from './themeChoice';
import { THEME_SWATCHES } from './themeSwatches';

/** The settings row for the color theme: the current theme's swatch and name, and the button that opens the choices. */
export function ThemeEntryRow({
  theme,
  name,
  onOpen,
  actionRef,
}: {
  theme: Theme;
  name: string;
  onOpen: () => void;
  actionRef?: Ref<HTMLButtonElement>;
}) {
  const { t } = useTranslation();
  const swatch = THEME_SWATCHES[themeValue(theme)];
  return (
    <SettingsEntryRow
      swatch={
        <span
          className="theme-tile theme-tile--static"
          style={{ '--tile-bg': swatch?.bg, '--tile-accent': swatch?.accent } as CSSProperties}
        >
          <span className="theme-tile__dot" />
        </span>
      }
      title={t('settings.theme')}
      body={name}
      action={t('settings.themeChange')}
      actionRef={actionRef}
      onOpen={onOpen}
    />
  );
}
