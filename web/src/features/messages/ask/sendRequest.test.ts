import { describe, expect, it } from 'vitest';
import { buildRequestForm } from './sendRequest';

describe('the multipart body of a request', () => {
  it('asks to plan, and to go on to implementation only when told to', () => {
    const plain = buildRequestForm('Add hello.txt', []);
    expect(plain.get('plan')).toBe('true');
    expect(plain.has('implement')).toBe(false);
    const through = buildRequestForm('Add hello.txt', [], undefined, { implement: true });
    expect(through.get('plan')).toBe('true');
    expect(through.get('implement')).toBe('true');
  });

  it('never sends implement for a request to a card', () => {
    const form = buildRequestForm('A note', [], 552, { implement: true });
    expect(form.get('targetTaskId')).toBe('552');
    expect(form.has('plan')).toBe(false);
    expect(form.has('implement')).toBe(false);
  });
});
