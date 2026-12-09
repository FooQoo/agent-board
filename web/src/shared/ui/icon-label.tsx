import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';

/**
 * An icon followed by its text, inside a Button. The icon box and the gap are fixed here, so every
 * button reads the same. A glyph that does not fill its box (the plus) passes the unused space on
 * its text side as `optical`, so the visible gap to the text matches the other icons.
 *
 * It is also the one waiting display of a button: while `busy`, the shared spinner takes the icon's
 * place (or comes before the text of a button without an icon) and the text stays as it is. Give
 * the Button the same `busy`, so it is blocked and tells assistive technology it is busy.
 */
export function IconLabel({
  icon: Icon,
  optical = 0,
  busy = false,
  children,
}: {
  /** Left out for a button that shows only its text until it waits. */
  icon?: LucideIcon;
  /** Unused space, in px, between the glyph and the text beyond what a full-width glyph has. */
  optical?: number;
  /** Replaces the icon with the shared spinner while the button's action waits for a response. */
  busy?: boolean;
  children: ReactNode;
}) {
  return (
    <span className="icon-label">
      {busy ? (
        <SpinnerIcon size="inherit" />
      ) : (
        Icon && <Icon aria-hidden="true" style={optical ? { marginRight: -optical } : undefined} />
      )}
      {children}
    </span>
  );
}
