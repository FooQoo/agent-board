import type { KeyboardEvent } from 'react';
import { ACCENTS, MODES, type Accent, type Mode, type Theme } from '../../../shared/theme';

export function isMode(value: string | undefined): value is Mode {
  return (MODES as readonly (string | undefined)[]).includes(value);
}

export function isAccent(value: string | undefined): value is Accent {
  return (ACCENTS as readonly (string | undefined)[]).includes(value);
}

export function themeValue(theme: Theme): string {
  return `${theme.mode}-${theme.accent}`;
}

/** A radio that also selects on Enter, as the dialogs are keyboard operated. */
export function selectOnEnter(event: KeyboardEvent<HTMLButtonElement>) {
  if (event.key === 'Enter') {
    event.preventDefault();
    event.currentTarget.click();
  }
}
