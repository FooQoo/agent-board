import { useEffect, useId, useRef, useState, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { ClockIcon } from 'lucide-react';
import { cn } from '@/shared/lib/classnames/utils';
import { Button } from '@/shared/ui/button';
import { DialogActions } from '@/shared/ui/dialog-actions';
import { Popover, PopoverContent, PopoverTrigger } from '@/shared/ui/popover';

const HOURS = Array.from({ length: 24 }, (_, i) => i);
const MINUTES = Array.from({ length: 60 }, (_, i) => i);
const pad = (n: number) => String(n).padStart(2, '0');

/** Splits `HH:mm` into hour and minute; anything else reads as midnight. */
function parse(value: string): [number, number] {
  const match = /^(\d{1,2}):(\d{2})$/.exec(value);
  if (!match) return [0, 0];
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  return [hour < 24 ? hour : 0, minute < 60 ? minute : 0];
}

/** One scrolling column of numbers: a listbox moved with the arrow keys or picked with the mouse. */
function TimeColumn({
  label,
  values,
  selected,
  onSelect,
  onConfirm,
  listRef,
}: {
  label: string;
  values: number[];
  selected: number;
  onSelect: (value: number) => void;
  onConfirm: () => void;
  listRef?: React.Ref<HTMLDivElement>;
}) {
  const baseId = useId();
  const optionId = (value: number) => `${baseId}-${value}`;
  // Keep the chosen number in view as the keys or a reopen move it.
  useEffect(() => {
    const option = document.getElementById(`${baseId}-${selected}`);
    if (typeof option?.scrollIntoView === 'function') option.scrollIntoView({ block: 'nearest' });
  }, [baseId, selected]);
  const last = values.length - 1;
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const index = values.indexOf(selected);
    const step: Partial<Record<string, number>> = {
      ArrowDown: index === last ? 0 : index + 1,
      ArrowUp: index === 0 ? last : index - 1,
      PageDown: Math.min(last, index + 10),
      PageUp: Math.max(0, index - 10),
      Home: 0,
      End: last,
    };
    const next = step[event.key];
    const value = next === undefined ? undefined : values[next];
    if (value !== undefined) {
      event.preventDefault();
      onSelect(value);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      onConfirm();
    }
  };
  return (
    <div
      ref={listRef}
      role="listbox"
      aria-label={label}
      aria-activedescendant={optionId(selected)}
      tabIndex={0}
      className="time-picker__column"
      onKeyDown={onKeyDown}
    >
      {values.map((value) => (
        // The listbox holds the focus and moves the choice with the keys (aria-activedescendant),
        // so an option is not a tab stop of its own and takes only the mouse.
        // biome-ignore lint/a11y/useFocusableInteractive: focus stays on the listbox (aria-activedescendant)
        // biome-ignore lint/a11y/useKeyWithClickEvents: the listbox's key handler moves the choice
        <div
          key={value}
          id={optionId(value)}
          role="option"
          aria-selected={value === selected}
          className="time-picker__option"
          onClick={() => onSelect(value)}
        >
          {pad(value)}
        </div>
      ))}
    </div>
  );
}

/**
 * A time field for the PC: a button that shows `HH:mm` and opens hour and minute columns. Moving
 * through the columns saves nothing; Set commits the time and Cancel, Escape, or a click outside
 * leaves the saved value as it was.
 */
export function TimePicker({
  label,
  value,
  disabled = false,
  rejected,
  onCommit,
}: {
  /** The visible name of the field. */
  label: string;
  /** The saved time, `HH:mm`. */
  value: string;
  disabled?: boolean;
  /** Why a time cannot be set, or null when it can. */
  rejected: (time: string) => string | null;
  onCommit: (time: string) => void;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [hour, setHour] = useState(0);
  const [minute, setMinute] = useState(0);
  const hourRef = useRef<HTMLDivElement>(null);
  const reasonId = useId();
  const draft = `${pad(hour)}:${pad(minute)}`;
  const reason = rejected(draft);

  const onOpenChange = (next: boolean) => {
    if (next) {
      const [h, m] = parse(value);
      setHour(h);
      setMinute(m);
    }
    setOpen(next);
  };
  const confirm = () => {
    if (reason) return;
    setOpen(false);
    if (draft !== value) onCommit(draft);
  };

  return (
    <div className="time-picker">
      <span className="time-picker__label" aria-hidden="true">
        {label}
      </span>
      <Popover open={open} onOpenChange={onOpenChange}>
        <PopoverTrigger asChild>
          <Button
            type="button"
            variant="outline"
            size="s"
            className="time-picker__trigger"
            disabled={disabled}
            aria-label={`${label}: ${value}`}
            data-time-picker=""
          >
            <span className="time-picker__value">{value}</span>
            <ClockIcon aria-hidden="true" />
          </Button>
        </PopoverTrigger>
        <PopoverContent
          align="start"
          className="time-picker__pop"
          aria-label={label}
          onOpenAutoFocus={(event) => {
            event.preventDefault();
            hourRef.current?.focus();
          }}
        >
          <div className="time-picker__columns">
            <TimeColumn
              label={t('mode.timeHour')}
              values={HOURS}
              selected={hour}
              onSelect={setHour}
              onConfirm={confirm}
              listRef={hourRef}
            />
            <TimeColumn
              label={t('mode.timeMinute')}
              values={MINUTES}
              selected={minute}
              onSelect={setMinute}
              onConfirm={confirm}
            />
          </div>
          <p
            className={cn('time-picker__reason', !reason && 'time-picker__reason--empty')}
            id={reasonId}
          >
            {reason ?? draft}
          </p>
          <DialogActions size="s">
            <Button type="button" variant="outline" size="s" onClick={() => setOpen(false)}>
              {t('mode.timeCancel')}
            </Button>
            <Button
              type="button"
              size="s"
              disabled={reason !== null}
              aria-describedby={reasonId}
              onClick={confirm}
            >
              {t('mode.timeSet')}
            </Button>
          </DialogActions>
        </PopoverContent>
      </Popover>
    </div>
  );
}
