import { ChevronDownIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { useId } from 'react';
import { RowButton } from '@/shared/ui/row-button';

/**
 * A panel of the editor's right column that folds. The header always shows; the content is kept
 * mounted while folded so a panel does not lose what it holds.
 */
export function CollapsibleSection({
  title,
  count,
  open,
  onToggle,
  children,
  icon,
}: {
  title: string;
  count?: number;
  open: boolean;
  onToggle: () => void;
  children: ReactNode;
  icon?: ReactNode;
}) {
  const bodyId = useId();
  return (
    <section className="collapsible" data-open={open ? 'true' : undefined}>
      <RowButton
        type="button"
        className="collapsible__head"
        aria-expanded={open}
        aria-controls={bodyId}
        onClick={onToggle}
      >
        {icon}
        <span className="collapsible__title">{title}</span>
        {count !== undefined && <span className="collapsible__count">{count}</span>}
        <ChevronDownIcon aria-hidden="true" focusable="false" className="collapsible__chevron" />
      </RowButton>
      <div id={bodyId} className="collapsible__body" hidden={!open}>
        {children}
      </div>
    </section>
  );
}
