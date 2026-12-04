import type { TFunction } from 'i18next';

const JSON_MALFORMED = /^The JSON is malformed: ([\s\S]*)\.$/;

/**
 * The reason of a file defect in the page's language. The server writes it in English when it
 * reads the file; a reason the board writes itself is translated, and what a parser says about
 * the file is kept as it is.
 */
export function problemReason(reason: string, t: TFunction): string {
  if (reason === 'QA.md is missing.') return t('detail.problemReason.qaMissing');
  const malformed = JSON_MALFORMED.exec(reason);
  if (malformed) return t('detail.problemReason.jsonMalformed', { detail: malformed[1] });
  return reason;
}
