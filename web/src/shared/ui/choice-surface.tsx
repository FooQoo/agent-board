import { type KeyboardEvent, type ReactNode, useRef } from 'react';
import { CheckIcon } from 'lucide-react';
import { Button } from '@/shared/ui/button';
import { Surface } from './surface/Surface';
import './choice-surface.css';

export interface ChoiceOption {
  value: string;
  /** What the row shows; it is cut with an ellipsis when it is too long. */
  label: ReactNode;
  /** The full name for the tooltip when the label may be cut. */
  title?: string;
  /** A short line beside the label, such as the tool of an agent. */
  hint?: ReactNode;
  disabled?: boolean;
}

/**
 * A drawer for choosing one of a few things: a dialog on the PC board, a bottom sheet on a phone. The
 * rows are single-choice buttons; the chosen one is checked, and choosing a row calls `onChoose`
 * (the caller closes the drawer). The arrow keys and typed letters move between the rows.
 */
export function ChoiceSurface({
  kind,
  title,
  closeLabel,
  options,
  value,
  exclusive = true,
  onChoose,
  onClose,
}: {
  kind: 'dialog' | 'sheet';
  title: string;
  closeLabel: string;
  options: readonly ChoiceOption[];
  /** The value that is chosen now, or `null` when none is. */
  value: string | null;
  /** False when this choice picker sits inside another modal or drawer (such as Ask AI or Run log). */
  exclusive?: boolean;
  onChoose: (value: string) => void;
  onClose: () => void;
}) {
  // The letters typed in a row: the focus jumps to the first row whose name starts with them.
  const typed = useRef({ text: '', at: 0 });
  const move = (event: KeyboardEvent<HTMLDivElement>) => {
    const rows = [
      ...event.currentTarget.querySelectorAll<HTMLButtonElement>('[role="radio"]:not(:disabled)'),
    ];
    const now = Date.now();
    const recent = typed.current.text !== '' && now - typed.current.at <= 700;
    // A space belongs to the typed name while one is being typed; otherwise it chooses the row.
    if (
      event.key.length === 1 &&
      (event.key !== ' ' || recent) &&
      !event.ctrlKey &&
      !event.metaKey
    ) {
      event.preventDefault();
      typed.current.text = (recent ? typed.current.text : '') + event.key.toLowerCase();
      typed.current.at = now;
      const match = rows.find((row) =>
        row.textContent?.trim().toLowerCase().startsWith(typed.current.text),
      );
      match?.focus();
      return;
    }
    if (event.key === 'Home' || event.key === 'End') {
      event.preventDefault();
      (event.key === 'Home' ? rows[0] : rows[rows.length - 1])?.focus();
      return;
    }
    const step = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0;
    if (step === 0) return;
    const at = rows.indexOf(document.activeElement as HTMLButtonElement);
    const next = rows[(at + step + rows.length) % rows.length];
    if (!next) return;
    event.preventDefault();
    next.focus();
  };
  return (
    <Surface
      kind={kind}
      title={title}
      closeLabel={closeLabel}
      exclusive={exclusive}
      onClose={onClose}
      className="choice-surface"
      initialFocusSelector='[role="radio"][aria-checked="true"]'
    >
      <div className="choice-list" role="radiogroup" aria-label={title} onKeyDown={move}>
        {options.map((option) => {
          const checked = option.value === value;
          return (
            <Button
              key={option.value}
              type="button"
              role="radio"
              aria-checked={checked}
              variant={checked ? 'outline' : 'ghost'}
              size="l"
              disabled={option.disabled}
              title={option.title}
              className="choice-list__row"
              onClick={() => onChoose(option.value)}
            >
              <span className="choice-list__check" aria-hidden="true">
                {checked && <CheckIcon />}
              </span>
              <span className="choice-list__label">{option.label}</span>
              {option.hint !== undefined && (
                <span className="choice-list__hint">{option.hint}</span>
              )}
            </Button>
          );
        })}
      </div>
    </Surface>
  );
}
