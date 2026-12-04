import { describe, expect, it } from 'vitest';
import { i18n } from '.';
import { problemReason } from './problemReason';

describe('problemReason', () => {
  const ja = i18n.getFixedT('ja');
  const en = i18n.getFixedT('en');

  it('writes the reasons the board gives in Japanese and keeps what the parser says', () => {
    expect(problemReason('QA.md is missing.', ja)).toBe('QA.md がありません。');
    expect(problemReason('The JSON is malformed: expected value at line 1 column 1.', ja)).toBe(
      'JSON の形式が正しくありません: expected value at line 1 column 1',
    );
  });

  it('keeps the English reason and any reason it does not know', () => {
    const malformed = 'The JSON is malformed: EOF while parsing.';
    expect(problemReason(malformed, en)).toBe(malformed);
    expect(problemReason('QA.md is missing.', en)).toBe('QA.md is missing.');
    expect(problemReason('unknown field `x`', ja)).toBe('unknown field `x`');
  });
});
