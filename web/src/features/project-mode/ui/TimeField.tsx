import { useId, useState, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { Input } from '@/shared/ui/input';

const pad = (n: number) => String(n).padStart(2, '0');

/**
 * Reads a typed time as `HH:mm`: `7:05`, `07:05`, `705`, and `0705` all read as `07:05`.
 * Returns null for anything that is not a time of day.
 */
export function normalizeTime(text: string): string | null {
  const match = /^(\d{1,2}):?(\d{2})$/.exec(text.trim());
  if (!match) return null;
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  if (hour > 23 || minute > 59) return null;
  return `${pad(hour)}:${pad(minute)}`;
}

/**
 * A time field for the PC: the saved `HH:mm` in a text field that takes the digits directly. Typing
 * saves nothing; Enter or leaving the field commits a valid time, and Escape puts the saved time
 * back. An unfinished or invalid time stays in the field with the reason under it.
 */
export function TimeField({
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
  /** Why a valid time cannot be set, or null when it can. */
  rejected: (time: string) => string | null;
  onCommit: (time: string) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const reasonId = useId();
  // null while the field shows the saved time; the typed text while it is being edited.
  const [draft, setDraft] = useState<string | null>(null);
  const [reason, setReason] = useState<string | null>(null);

  const commit = () => {
    if (draft === null) return;
    const time = normalizeTime(draft);
    const why = time === null ? t('mode.invalidTime') : rejected(time);
    if (time === null || why) {
      setReason(why);
      return;
    }
    setDraft(null);
    setReason(null);
    if (time !== value) onCommit(time);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'Enter') {
      event.preventDefault();
      commit();
    } else if (event.key === 'Escape' && draft !== null) {
      // Escape puts the saved time back; it does not close the dialog around the field.
      event.preventDefault();
      event.stopPropagation();
      setDraft(null);
      setReason(null);
    }
  };

  return (
    <div className="time-field">
      <label htmlFor={id}>
        <span>{label}</span>
        <Input
          id={id}
          type="text"
          inputMode="numeric"
          autoComplete="off"
          spellCheck={false}
          maxLength={5}
          placeholder="HH:mm"
          className="time-field__input"
          value={draft ?? value}
          disabled={disabled}
          aria-invalid={reason ? true : undefined}
          aria-describedby={reason ? reasonId : undefined}
          data-time-field=""
          onChange={(event) => {
            setDraft(event.target.value);
            setReason(null);
          }}
          onKeyDown={onKeyDown}
          onBlur={commit}
        />
      </label>
      {reason ? (
        <p id={reasonId} className="time-field__reason">
          {reason}
        </p>
      ) : null}
    </div>
  );
}
