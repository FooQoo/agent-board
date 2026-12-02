import { useId } from 'react';
import { Badge } from '@/shared/ui/badge';
import { RadioGroupItem } from '@/shared/ui/radio-group';
import './versions.css';

export function OptionText({ label, hint }: { label: string; hint?: string }) {
  return (
    <span className="ver-opt">
      <span className="ver-opt__label">{label}</span>
      {hint && <span className="ver-opt__hint">{hint}</span>}
    </span>
  );
}

/** One radio choice as a whole-row target; the label names the radio through `htmlFor`. */
export function OptionRow({
  value,
  checked,
  disabled,
  label,
  hint,
  mark,
  markLabel,
}: {
  value: string;
  checked: boolean;
  disabled?: boolean;
  label: string;
  hint?: string;
  /** A small mark after the label, such as "Release version". */
  mark?: string;
  /** What the mark says to a screen reader or on hover, when the mark itself is a symbol. */
  markLabel?: string;
}) {
  const id = useId();
  return (
    <label htmlFor={id} className="ver-option" data-checked={checked} data-disabled={disabled}>
      <RadioGroupItem id={id} value={value} disabled={disabled} />
      <OptionText label={label} hint={hint} />
      {mark && (
        <Badge variant="accent" className="ml-auto" title={markLabel}>
          {mark}
        </Badge>
      )}
    </label>
  );
}
