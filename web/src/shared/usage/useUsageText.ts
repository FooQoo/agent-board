import { useTranslation } from 'react-i18next';
import { formatCosts, formatTokens, tokenParts } from './format';
import type { Usage } from './types';

/** Writes a usage in the UI language: the headline (`12.3k tokens · $0.42`) and the split by kind. */
export function useUsageText() {
  const { t, i18n } = useTranslation();
  const locale = i18n.resolvedLanguage ?? i18n.language;
  return {
    /** The token total and, when the provider reported them, the costs. */
    headline(usage: Usage): string {
      const costs = formatCosts(usage.costs, locale);
      const tokens = t('usage.tokens', { value: formatTokens(usage.tokens.total, locale) });
      return costs === '' ? tokens : `${tokens} · ${costs}`;
    },
    /** `Input 1.2k · Output 3.4k …`: only the kinds that have tokens. */
    split(usage: Usage): string {
      return tokenParts(usage.tokens)
        .map((part) => `${t(`usage.kind.${part.kind}`)} ${formatTokens(part.value, locale)}`)
        .join(' · ');
    },
  };
}
