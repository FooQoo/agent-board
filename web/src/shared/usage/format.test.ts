import { describe, expect, it } from 'vitest';
import { formatCost, formatCosts, formatTokens, tokenParts } from './format';

describe('formatTokens', () => {
  it('writes a compact count in the UI language', () => {
    expect(formatTokens(950, 'en')).toBe('950');
    expect(formatTokens(12300, 'en')).toBe('12.3K');
    expect(formatTokens(1_500_000, 'en')).toBe('1.5M');
    expect(formatTokens(12300, 'ja')).toBe('1.2万');
  });
});

describe('formatCost', () => {
  it('writes an ISO code as money', () => {
    expect(formatCost({ amount: 0.42, currency: 'USD' }, 'en')).toBe('$0.42');
    expect(formatCost({ amount: 12.345, currency: 'USD' }, 'en')).toBe('$12.35');
    expect(formatCost({ amount: 0.0042, currency: 'USD' }, 'en')).toBe('$0.0042');
  });

  it('writes a unit that is not an ISO code after the amount', () => {
    expect(formatCost({ amount: 12, currency: 'credits' }, 'en')).toBe('12 credits');
    expect(formatCost({ amount: 1.5, currency: 'credits' }, 'ja')).toBe('1.5 credits');
  });

  it('joins the costs of several currencies and writes nothing without a cost', () => {
    const costs = [
      { amount: 0.5, currency: 'USD' },
      { amount: 20, currency: 'credits' },
    ];
    expect(formatCosts(costs, 'en')).toBe('$0.50 + 20 credits');
    expect(formatCosts([], 'en')).toBe('');
  });
});

describe('tokenParts', () => {
  it('lists only the kinds that have tokens', () => {
    const tokens = { input: 5, output: 0, cacheRead: 7, cacheWrite: 0, thought: 0, total: 12 };
    expect(tokenParts(tokens)).toEqual([
      { kind: 'input', value: 5 },
      { kind: 'cacheRead', value: 7 },
    ]);
  });
});
