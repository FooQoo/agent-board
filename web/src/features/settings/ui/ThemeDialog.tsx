import {
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type FormEvent,
} from 'react';
import { useTranslation } from 'react-i18next';
import { CheckIcon } from 'lucide-react';
import { RadioGroup as RadioGroupPrimitive } from 'radix-ui';
import { Button } from '@/shared/ui/button';
import { DialogActions } from '@/shared/ui/dialog-actions';
import { IconLabel } from '@/shared/ui/icon-label';
import { RadioGroup } from '@/shared/ui/radio-group';
import { Surface } from '../../../shared/ui/surface/Surface';
import { ACCENTS, clearThemePreview, MODES, previewTheme, type Theme } from '../../../shared/theme';
import { THEME_SWATCHES } from './themeSwatches';
import { isAccent, isMode, selectOnEnter, themeValue } from './themeChoice';
import '../../../shared/styles/modal.css';

/**
 * The color theme picker previews a choice on the whole page until the dialog closes.
 */
export function ThemeDialog({
  kind,
  theme,
  themeName,
  saveError,
  onSave,
  onClose,
  returnFocusTo,
}: {
  kind: 'dialog' | 'sheet';
  theme: Theme;
  themeName: (theme: Theme) => string;
  saveError: boolean;
  /** Applies and saves the chosen theme. It resolves true when the theme was saved. */
  onSave: (theme: Theme) => Promise<boolean>;
  onClose: () => void;
  returnFocusTo?: () => HTMLElement | null;
}) {
  const { t } = useTranslation();
  const title = t('settings.theme');
  const [draft, setDraft] = useState<Theme | null>(null);
  const [saving, setSaving] = useState(false);
  // Set synchronously so a second submit in the same tick is refused.
  const savingRef = useRef(false);
  const formId = useId();
  const selection = draft ?? theme;
  useLayoutEffect(() => clearThemePreview, []);
  const save = async (event: FormEvent) => {
    event.preventDefault();
    if (savingRef.current) return;
    savingRef.current = true;
    setSaving(true);
    const saved = await onSave(selection);
    savingRef.current = false;
    setSaving(false);
    if (saved) onClose();
  };
  return (
    <Surface
      kind={kind}
      title={title}
      closeLabel={t('dialog.close')}
      onClose={onClose}
      className="theme-dialog"
      initialFocusSelector='[role="radio"][aria-checked="true"]'
      returnFocusTo={returnFocusTo}
      footer={
        <DialogActions>
          <Button type="button" variant="outline" disabled={saving} onClick={onClose}>
            {t('dialog.cancel')}
          </Button>
          <Button type="submit" form={formId} busy={saving}>
            <IconLabel busy={saving}>{t('editor.save')}</IconLabel>
          </Button>
        </DialogActions>
      }
    >
      <form id={formId} className="contents" onSubmit={(event) => void save(event)} noValidate>
        <p className="theme-dialog__current">{themeName(selection)}</p>
        <RadioGroup
          className="theme-rows"
          aria-label={title}
          value={themeValue(selection)}
          disabled={saving}
          onValueChange={(value) => {
            const [mode, accent] = value.split('-');
            if (isMode(mode) && isAccent(accent)) {
              const next = { mode, accent };
              setDraft(next);
              previewTheme(next);
            }
          }}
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
                      <span className="theme-tile__swatch" aria-hidden="true">
                        <span className="theme-tile__dot" />
                        <CheckIcon className="theme-tile__check" />
                      </span>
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
      </form>
    </Surface>
  );
}
