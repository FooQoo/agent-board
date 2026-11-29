import { useId } from 'react';
import { RadioGroup, RadioGroupItem } from '@/shared/ui/radio-group';

/**
 * Two ways to send, side by side: the same width and height, and the picked one told apart by its
 * frame. `second` says whether the second cell is picked.
 */
export function ChoiceCells({
  label,
  labels,
  second,
  disabled,
  onChange,
}: {
  label: string;
  labels: readonly [string, string];
  second: boolean;
  disabled?: boolean;
  onChange: (second: boolean) => void;
}) {
  const name = useId();
  return (
    <RadioGroup
      className="ask-target__choices"
      aria-label={label}
      value={second ? 'second' : 'first'}
      disabled={disabled}
      onValueChange={(value) => onChange(value === 'second')}
    >
      {(['first', 'second'] as const).map((value, index) => (
        <label
          key={value}
          htmlFor={`${name}-${value}`}
          className="ask-target__choice"
          data-checked={(value === 'second') === second}
        >
          <RadioGroupItem value={value} id={`${name}-${value}`} />
          {labels[index]}
        </label>
      ))}
    </RadioGroup>
  );
}
