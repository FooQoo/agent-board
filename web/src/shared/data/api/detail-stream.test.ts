import { expect, it } from 'vitest';
import { parseDetailLine, readDetailStream } from './detail-stream';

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

it('reads the run event of a task and keeps the route answers as they are', () => {
  const event = parseDetailLine(
    '{"type":"run","hasTool":true,"run":{"state":"none","workId":null},"epicRun":{"state":"idle","hasRun":false}}',
  );
  expect(event).toEqual({
    type: 'run',
    hasTool: true,
    run: { state: 'none', workId: null },
    epicRun: { state: 'idle', hasRun: false },
  });
  const plain = parseDetailLine('{"type":"run","hasTool":false,"run":{"state":"none"}}');
  expect(plain).toEqual({ type: 'run', hasTool: false, run: { state: 'none' } });
});

it('refuses a run event without a state or with another field', () => {
  expect(() => parseDetailLine('{"type":"run","hasTool":true,"run":{}}')).toThrow();
  expect(() => parseDetailLine('{"type":"run","hasTool":true,"run":null}')).toThrow();
  expect(() =>
    parseDetailLine('{"type":"run","hasTool":true,"run":{"state":"none"},"x":1}'),
  ).toThrow();
});

it('accepts one run event after the attachments of a task document, and no other place', () => {
  const head = [
    '{"type":"start","resource":"task","id":1,"projectId":"p","sections":["document"],"versions":{"document":"v"}}',
    '{"type":"section-start","section":"document"}',
    '{"type":"attachments","items":[]}',
  ];
  const run = '{"type":"run","hasTool":true,"run":{"state":"none"}}';
  const block = '{"type":"block","kind":"markdown","text":"x"}';
  const tail = [
    '{"type":"section-end","section":"document","count":1}',
    '{"type":"complete","versions":{"document":"v"}}',
  ];
  const read = (lines: string[]) => readDetailStream(lines.join('\n'));
  expect(read([...head, run, block, ...tail])).toHaveLength(7);
  expect(() => read([...head, run, run, block, ...tail])).toThrow();
  expect(() => read([...head, block, run, ...tail])).toThrow();
});
