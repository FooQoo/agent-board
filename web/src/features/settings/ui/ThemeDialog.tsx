import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { CheckIcon } from 'lucide-react';
import { RadioGroup as RadioGroupPrimitive } from 'radix-ui';
import { RadioGroup } from '@/shared/ui/radio-group';
import { Surface } from '../../../shared/ui/surface/Surface';
import { ACCENTS, MODES, type Theme } from '../../../shared/theme';
import { THEME_SWATCHES } from './themeSwatches';
import { selectOnEnter, themeValue } from './themeChoice';
import '../../../shared/styles/modal.css';

/**
 * The color theme choices in a dialog of their own (a bottom sheet on the phone). A choice applies
 * at once, so there is no OK or Cancel; the caller applies and saves it.
 */
export function ThemeDialog({
  kind,
  theme,
  themeName,
  saveError,
  layered = false,
  onChoose,
  onClose,
  returnFocusTo,
}: {
  kind: 'dialog' | 'sheet';
  theme: Theme;
  themeName: (theme: Theme) => string;
  saveError: boolean;
  /** The dialog opens over another dialog, so it adds no second scrim. */
  layered?: boolean;
  onChoose: (value: string) => void;
  onClose: () => void;
  returnFocusTo?: () => HTMLElement | null;
}) {
  const { t } = useTranslation();
  const title = t('settings.theme');
  return (
    <Surface
      kind={kind}
      title={title}
      closeLabel={t('dialog.close')}
      onClose={onClose}
      className="theme-dialog"
      overlayClassName={layered ? 'dialog-overlay--layered' : undefined}
      initialFocusSelector='[role="radio"][aria-checked="true"]'
      returnFocusTo={returnFocusTo}
    >
      <p className="theme-dialog__current">{themeName(theme)}</p>
      <RadioGroup
        className="theme-rows"
        aria-label={title}
        value={themeValue(theme)}
        onValueChange={onChoose}
      >
        {MODES.map((mode) => (
          <div className="theme-row" key={mode}>
            <span className="theme-row__mode">{t(`settings.${mode}`)}</span>
            <div className="theme-row__tiles">
              {ACCENTS.map((accent) => {
                const value = themeValue({ mode, accent });
                const swatch = THEME_SWATCHES[value];
                return (
                  <RadioGroupPrimitive.Item
                    key={value}
                    value={value}
                    className="theme-tile"
                    aria-label={themeName({ mode, accent })}
                    title={themeName({ mode, accent })}
                    style={
                      {
                        '--tile-bg': swatch?.bg,
                        '--tile-accent': swatch?.accent,
                      } as CSSProperties
                    }
                    onKeyDown={selectOnEnter}
                  >
                    <span className="theme-tile__dot" aria-hidden="true" />
                    <CheckIcon className="theme-tile__check" aria-hidden="true" />
                  </RadioGroupPrimitive.Item>
                );
              })}
            </div>
          </div>
        ))}
      </RadioGroup>
      {saveError && (
        <p className="modal__error" role="alert">
          {t('dialog.saveFailed')}
        </p>
      )}
    </Surface>
  );
}
