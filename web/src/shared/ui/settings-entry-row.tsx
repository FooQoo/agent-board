import { useId, type ReactNode, type Ref } from 'react';
import type { LucideIcon } from 'lucide-react';
import { Button } from '@/shared/ui/button';
import '../styles/settings-entry.css';

/**
 * One entry row of the settings dialog: an icon tile, a title over one line of description, and an
 * outlined button that opens the feature. The notifications and the remote connection share it, so both
 * rows look and wrap the same.
 */
export function SettingsEntryRow({
  icon: Icon,
  swatch,
  title,
  body,
  action,
  actionRef,
  disabled = false,
  onOpen,
  children,
}: {
  /** The icon in the tile. A row gives either this or `swatch`. */
  icon?: LucideIcon;
  /** A small preview, such as the current color theme, drawn in place of the icon tile. */
  swatch?: ReactNode;
  title: string;
  body: string;
  /** The button's label. A row with no label is a note with no button. */
  action?: string;
  /** The button's ref, for the dialog it opens to return the focus to it. */
  actionRef?: Ref<HTMLButtonElement>;
  disabled?: boolean;
  onOpen?: () => void;
  /** Controls kept in the row itself, in the place of the button (such as a switch and two fields). */
  children?: ReactNode;
}) {
  const titleId = useId();
  const bodyId = useId();
  return (
    <section className="settings-entry" aria-labelledby={titleId}>
      <div className="settings-entry__grid">
        <span
          className={swatch ? 'settings-entry__swatch' : 'settings-entry__icon'}
          aria-hidden="true"
        >
          {swatch ?? (Icon ? <Icon strokeWidth={1.5} /> : null)}
        </span>
        <div className="settings-entry__copy">
          <h3 id={titleId} className="settings-entry__title">
            {title}
          </h3>
          <p id={bodyId} className="settings-entry__body">
            {body}
          </p>
        </div>
        {action !== undefined && onOpen !== undefined ? (
          <Button
            type="button"
            variant="outline"
            size="m"
            ref={actionRef}
            className="settings-entry__action"
            aria-describedby={bodyId}
            disabled={disabled}
            onClick={onOpen}
          >
            {action}
          </Button>
        ) : null}
        {children ? <div className="settings-entry__controls">{children}</div> : null}
      </div>
    </section>
  );
}
