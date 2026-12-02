import { ChevronDownIcon, ListChecksIcon } from 'lucide-react';
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { progressOf } from './model/acceptance';
import type { AcceptanceItem } from '../../../shared/api/contracts';
import { AcceptanceEditor } from './AcceptanceEditor';
import { AcceptanceView } from './AcceptanceView';
import { RowButton } from '@/shared/ui/row-button';
import './acceptance-edit.css';
import './conditions-dock.css';

/**
 * The completion conditions of a card or epic, held at the bottom of its dialog outside the scrolling
 * body. It starts folded to a line with the count; opening it shows the editor.
 */
export function ConditionsDock({
  id,
  items,
  onChange,
  disabled = false,
  readOnly = false,
}: {
  /** Where the outline's link goes. */
  id?: string;
  items: readonly AcceptanceItem[];
  onChange?: (items: AcceptanceItem[]) => void;
  disabled?: boolean;
  /** The detail panel shows the conditions and does not edit them. */
  readOnly?: boolean;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const bodyId = useId();
  const { done, total } = progressOf(items);
  return (
    <section
      id={id}
      className="conditions-dock"
      data-open={open ? 'true' : undefined}
      data-read-only={readOnly ? 'true' : undefined}
    >
      <RowButton
        type="button"
        className="conditions-dock__head"
        aria-expanded={open}
        aria-controls={bodyId}
        onClick={() => setOpen((current) => !current)}
      >
        <ListChecksIcon aria-hidden="true" focusable="false" className="conditions-dock__icon" />
        <span className="conditions-dock__title">{t('acceptanceEdit.title')}</span>
        <span className="conditions-dock__count">
          {t('acceptanceEdit.progress', { done, total })}
        </span>
        <ChevronDownIcon
          aria-hidden="true"
          focusable="false"
          className="conditions-dock__chevron"
        />
      </RowButton>
      <div id={bodyId} className="conditions-dock__body" hidden={!open}>
        {readOnly || onChange === undefined ? (
          <AcceptanceView items={items} embedded />
        ) : (
          <AcceptanceEditor items={items} onChange={onChange} disabled={disabled} embedded />
        )}
      </div>
    </section>
  );
}
