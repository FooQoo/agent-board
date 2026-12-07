import type { UsageCost, UsageTokens } from './types';

/** A token count as a person reads it: `12.3k` in English, `1.2万` in Japanese. */
export function formatTokens(value: number, locale: string): string {
  return new Intl.NumberFormat(locale, { notation: 'compact', maximumFractionDigits: 1 }).format(
    value,
  );
}

/** Three letters can be an ISO 4217 code; anything else (`credits`) is a unit of the provider's own. */
const ISO_CODE = /^[A-Za-z]{3}$/;

/**
 * One cost as the provider reported it. An ISO code is written as money in the UI language
 * (`$0.42`); any other unit is written after the amount (`12 credits`). Nothing is converted.
 */
export function formatCost(cost: UsageCost, locale: string): string {
  const digits = Math.abs(cost.amount) >= 1 ? 2 : 4;
  if (ISO_CODE.test(cost.currency)) {
    try {
      return new Intl.NumberFormat(locale, {
        style: 'currency',
        currency: cost.currency.toUpperCase(),
        maximumFractionDigits: digits,
      }).format(cost.amount);
    } catch {
      // Falls through: a code the runtime does not know is written as a unit.
    }
  }
  const amount = new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(
    cost.amount,
  );
  return `${amount} ${cost.currency}`;
}

/** Every cost of a usage, joined; a total of runs in two currencies keeps both. Empty without costs. */
export function formatCosts(costs: readonly UsageCost[], locale: string): string {
  return costs.map((cost) => formatCost(cost, locale)).join(' + ');
}

/** The kinds of tokens a usage splits into, in the order they are written; `total` is not one. */
export const TOKEN_KINDS = ['input', 'output', 'cacheRead', 'cacheWrite', 'thought'] as const;
export type TokenKind = (typeof TOKEN_KINDS)[number];

/** The kinds that have tokens, with their counts, so a line never lists a zero. */
export function tokenParts(tokens: UsageTokens): { kind: TokenKind; value: number }[] {
  return TOKEN_KINDS.map((kind) => ({ kind, value: tokens[kind] })).filter(
    (part) => part.value > 0,
  );
}
