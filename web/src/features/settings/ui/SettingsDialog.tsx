import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { CloseButton } from '@/shared/ui/button';
import { Dialog, DialogContent, DialogTitle } from '@/shared/ui/dialog';
import { useWrite } from '../../../shared/data/react/use-write';
import { restoreBoardFocus } from '../../../shared/lib/modals/modalSwitch';
import { useExclusiveModal } from '../../../shared/lib/modals/useExclusiveModal';
import { Surface } from '../../../shared/ui/surface/Surface';
import { THEME_SWATCHES } from './themeSwatches';
import { RadioGroup, RadioGroupItem } from '@/shared/ui/radio-group';
import '../../../shared/styles/modal.css';
import {
  markLocalChoice,
  savePreferences,
  type PreferencesEndpoint,
  type PreferencesPatch,
} from '../../../shared/preferences';
import { selectLocale, type Locale, type LocaleStorageProvider } from '../../../shared/i18n';
import {
  applyTheme,
  cacheTheme,
  currentTheme,
  type Theme,
  type ThemeStorageProvider,
} from '../../../shared/theme';
import { ThemeDialog } from './ThemeDialog';
import { ThemeEntryRow } from './ThemeEntryRow';
import { selectOnEnter } from './themeChoice';

export { THEME_SWATCHES };

const LOCALES: readonly Locale[] = ['ja', 'en'];

export function SettingsDialog({
  open,
  onOpenChange,
  restoreFocusRef,
  localeStorageProvider,
  themeStorageProvider,
  extra,
  preferencesEndpoint,
  kind = 'dialog',
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Where the focus goes when the dialog closes (the settings button). */
  restoreFocusRef?: { current: HTMLElement | null };
  /** Optional persistence boundary for isolated stories and deterministic tests. */
  localeStorageProvider?: LocaleStorageProvider;
  themeStorageProvider?: ThemeStorageProvider;
  /** Further settings the page adds below the theme, such as the remote connection. */
  extra?: ReactNode;
  /** Where the choice is saved. Without it the choice stays in the browser copy only. */
  preferencesEndpoint?: PreferencesEndpoint;
  /** `sheet`: a bottom sheet for the phone. */
  kind?: 'dialog' | 'sheet';
}) {
  const { t, i18n } = useTranslation();
  const [theme, setTheme] = useState<Theme>(currentTheme);
  const [saveError, setSaveError] = useState(false);
  const openerRef = useRef<Element | null>(null);
  const languageId = useId();
  const changeRef = useRef<HTMLButtonElement | null>(null);
  const [themeOpen, setThemeOpen] = useState(false);
  const locale: Locale = i18n.resolvedLanguage === 'ja' ? 'ja' : 'en';
  const themeName = (value: Theme) =>
    t('settings.themeName', {
      mode: t(`settings.${value.mode}`),
      color: t(`settings.colors.${value.accent}`),
    });

  useEffect(() => {
    if (open) setTheme(currentTheme());
  }, [open]);

  useExclusiveModal(kind === 'dialog' && open, {
    onClose: () => onOpenChange(false),
    getBoardFocus: () =>
      restoreFocusRef?.current ??
      (openerRef.current instanceof HTMLElement ? openerRef.current : null),
  });

  // A `preferences` event changes the page while the dialog is open; keep the tiles in step.
  useEffect(() => {
    const observer = new MutationObserver(() => setTheme(currentTheme()));
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-mode', 'data-accent'],
    });
    return () => observer.disconnect();
  }, []);

  // The save goes through `savePreferences`, which keeps the saves in the order they were chosen.
  const saveChoice = useWrite<unknown, { endpoint: PreferencesEndpoint; patch: PreferencesPatch }>({
    mutationFn: ({ endpoint, patch }) => savePreferences(endpoint, patch),
    onSuccess: () => setSaveError(false),
    onError: () => setSaveError(true),
  });

  /** Shows the choice at once, then saves it; a failed save is shown in the dialog. */
  const save = (cached: boolean, patch: { locale?: Locale; theme?: Theme }) => {
    if (!preferencesEndpoint) {
      markLocalChoice();
      setSaveError(!cached);
      return;
    }
    saveChoice.mutate({ endpoint: preferencesEndpoint, patch });
  };

  /** Applies the theme chosen in the theme dialog and saves it; true when it was saved. */
  const saveTheme = async (next: Theme): Promise<boolean> => {
    if (!preferencesEndpoint) {
      const persisted = cacheTheme(next, themeStorageProvider);
      setSaveError(!persisted);
      if (persisted) {
        markLocalChoice();
        applyTheme(next);
      }
      return persisted;
    }
    try {
      await saveChoice.mutateAsync({ endpoint: preferencesEndpoint, patch: { theme: next } });
      return true;
    } catch {
      return false;
    }
  };

  const chooseLocale = (value: string) => {
    const next: Locale = value === 'ja' ? 'ja' : 'en';
    const result = selectLocale(next, localeStorageProvider);
    save(result.persisted, { locale: next });
  };

  const content = (
    <>
      <section className="settings__section settings__section--language">
        <h3 className="settings__heading" id={languageId}>
          {t('settings.language')}
        </h3>
        <RadioGroup
          className="language-choices"
          data-language-group=""
          aria-labelledby={languageId}
          value={locale}
          onValueChange={chooseLocale}
        >
          {LOCALES.map((value) => (
            <label
              key={value}
              htmlFor={`${languageId}-${value}`}
              className="language-choices__option"
              data-checked={value === locale}
            >
              <RadioGroupItem
                id={`${languageId}-${value}`}
                value={value}
                onKeyDown={selectOnEnter}
              />
              {value === 'ja' ? t('language.japanese') : t('language.english')}
            </label>
          ))}
        </RadioGroup>
      </section>

      <ThemeEntryRow
        theme={theme}
        name={themeName(theme)}
        actionRef={changeRef}
        onOpen={() => {
          onOpenChange(false);
          setThemeOpen(true);
        }}
      />

      {extra}

      {saveError && (
        <p className="modal__error" role="alert">
          {t('dialog.saveFailed')}
        </p>
      )}
      <p className="settings__note">{t('settings.note')}</p>
    </>
  );

  const themeDialog = themeOpen ? (
    <ThemeDialog
      kind={kind}
      theme={theme}
      themeName={themeName}
      saveError={saveError}
      onSave={saveTheme}
      onClose={() => setThemeOpen(false)}
      returnFocusTo={() =>
        restoreFocusRef?.current ??
        (openerRef.current instanceof HTMLElement ? openerRef.current : null)
      }
    />
  ) : null;

  if (kind === 'sheet') {
    return (
      <>
        {open ? (
          <Surface
            kind="sheet"
            title={t('settings.title')}
            closeLabel={t('dialog.close')}
            onClose={() => onOpenChange(false)}
            returnFocusTo={() => restoreFocusRef?.current ?? null}
            className="settings-sheet"
          >
            {content}
          </Surface>
        ) : null}
        {themeDialog}
      </>
    );
  }

  return (
    <>
      {open ? (
        <Dialog open onOpenChange={onOpenChange}>
          <DialogContent
            className="modal settings-dialog"
            showCloseButton={false}
            aria-describedby={undefined}
            onOpenAutoFocus={(event) => {
              event.preventDefault();
              openerRef.current = document.activeElement;
              document
                .querySelector<HTMLElement>(
                  '[data-language-group] [role="radio"][aria-checked="true"]',
                )
                ?.focus();
            }}
            onCloseAutoFocus={(event) => {
              event.preventDefault();
              const target = restoreFocusRef?.current ?? openerRef.current;
              restoreBoardFocus(target instanceof HTMLElement ? target : null);
            }}
          >
            <div className="modal__header">
              <DialogTitle className="modal__title">{t('settings.title')}</DialogTitle>
              <CloseButton
                className="modal__close"
                aria-label={t('dialog.close')}
                onClick={() => onOpenChange(false)}
              />
            </div>

            {content}
          </DialogContent>
        </Dialog>
      ) : null}
      {themeDialog}
    </>
  );
}
