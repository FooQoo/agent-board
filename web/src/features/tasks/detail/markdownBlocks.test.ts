import { describe, expect, it } from 'vitest';
import { withoutLeadingTitle } from './markdownBlocks';

const block = (text: string) => ({ kind: 'markdown' as const, text });

describe('withoutLeadingTitle', () => {
  it('drops the first heading when it equals the title', () => {
    expect(withoutLeadingTitle([block('# Login\n\nBody text')], 'Login')).toEqual([
      block('Body text'),
    ]);
  });

  it('drops a block that held only the heading', () => {
    expect(withoutLeadingTitle([block('# Login\n'), block('More')], 'Login')).toEqual([
      block('More'),
    ]);
  });

  it('keeps a different heading, a deeper heading, and a missing title', () => {
    const blocks = [block('# Other\n\nBody')];
    expect(withoutLeadingTitle(blocks, 'Login')).toBe(blocks);
    expect(withoutLeadingTitle([block('## Login\n')], 'Login')).toEqual([block('## Login\n')]);
    expect(withoutLeadingTitle(blocks, undefined)).toBe(blocks);
  });
});
