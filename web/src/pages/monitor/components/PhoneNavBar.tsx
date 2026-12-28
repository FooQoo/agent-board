import { ArchiveIcon, KanbanIcon, LampIcon, SettingsIcon, type LucideIcon } from 'lucide-react';
import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { RowButton } from '@/shared/ui/row-button';
import './phone-nav.css';

export type PhoneNavItem = 'board' | 'lamp' | 'archive' | 'settings';

export interface PhoneNavBarProps {
  /** The item of whatever is open above the board; the board when nothing is. */
  current?: PhoneNavItem;
  /** There is no way to read the archive: the Archive item is dimmed and cannot be tapped. */
  archiveDisabled?: boolean;
  onBoard: () => void;
  /** Shows the Lamp screen. */
  onLamp: () => void;
  /** Opens the list of archived tasks. */
  onArchive: () => void;
  onSettings: () => void;
}

interface Entry {
  id: PhoneNavItem;
  label: string;
  /** The name a screen reader hears, where it says more than the label. */
  name?: string;
  icon: LucideIcon;
  disabled?: boolean;
  onPick: () => void;
}

/**
 * The phone screen's bottom bar: Board, Lamp, Archive and Settings. Lamp shows the Lamp screen in
 * place of the lanes; Archive opens the list of archived tasks and Settings the settings drawer. The bar keeps clear of the home indicator through the `--safe-*` variables.
 *
 * While it is mounted the root carries `data-phone-nav`, which gives `--phone-nav-height` its value
 * (see phone-nav.css): the sheets stop above the bar, and the bar stays in front of them and
 * stays tappable. Drawer ignores an outside tap on `[data-phone-nav-bar]` instead of dismissing.
 */
export function PhoneNavBar({
  current = 'board',
  archiveDisabled = false,
  onBoard,
  onLamp,
  onArchive,
  onSettings,
}: PhoneNavBarProps) {
  const { t } = useTranslation();
  useEffect(() => {
    const root = document.documentElement;
    root.setAttribute('data-phone-nav', '');
    return () => root.removeAttribute('data-phone-nav');
  }, []);
  const entries: Entry[] = [
    { id: 'board', label: t('monitor.nav.board'), icon: KanbanIcon, onPick: onBoard },
    { id: 'lamp', label: t('lamp.title'), icon: LampIcon, onPick: onLamp },
    {
      id: 'archive',
      label: t('archive.title'),
      name: t('archive.listTitle'),
      icon: ArchiveIcon,
      disabled: archiveDisabled,
      onPick: onArchive,
    },
    { id: 'settings', label: t('settings.title'), icon: SettingsIcon, onPick: onSettings },
  ];
  return (
    <nav className="phone-nav" data-phone-nav-bar="" aria-label={t('monitor.nav.label')}>
      {entries.map(({ id, label, name, icon: Icon, disabled, onPick }) => {
        const selected = current === id;
        return (
          <RowButton
            key={id}
            type="button"
            className="phone-nav__item"
            aria-current={selected ? 'page' : undefined}
            aria-label={name ?? label}
            disabled={disabled}
            data-selected={selected}
            onClick={onPick}
          >
            <span className="phone-nav__icon">
              <Icon aria-hidden="true" />
            </span>
            <span className="phone-nav__label">{label}</span>
          </RowButton>
        );
      })}
    </nav>
  );
}
