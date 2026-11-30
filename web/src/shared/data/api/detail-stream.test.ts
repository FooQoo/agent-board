import { expect, it } from 'vitest';
import { parseDetailLine } from './detail-stream';

it('reads the mark of an entry an orchestrator wrote and leaves other entries as they were', () => {
  const marked = parseDetailLine(
    '{"type":"history-item","at":"2026-11-30T00:00:00Z","reason":"Moved.","by":"orchestrator"}',
  );
  expect(marked).toEqual({
    type: 'history-item',
    at: '2026-11-30T00:00:00Z',
    reason: 'Moved.',
    by: 'orchestrator',
  });
  const plain = parseDetailLine(
    '{"type":"history-item","at":"2026-11-30T00:00:00Z","reason":"Moved."}',
  );
  expect(plain).toEqual({ type: 'history-item', at: '2026-11-30T00:00:00Z', reason: 'Moved.' });
});

it('refuses any other mark', () => {
  expect(() =>
    parseDetailLine(
      '{"type":"history-item","at":"2026-11-30T00:00:00Z","reason":"x","by":"robot"}',
    ),
  ).toThrow();
});
