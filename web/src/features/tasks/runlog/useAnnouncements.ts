import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ChatRow, NoteStage } from './noteDelivery';

/** How long news is held, so a burst is read once and not message by message. */
const DEBOUNCE_MS = 800;
const SNIPPET = 120;

function snippet(text: string): string {
  const flat = text.replace(/\s+/g, ' ').trim();
  return flat.length > SNIPPET ? `${flat.slice(0, SNIPPET)}…` : flat;
}

/**
 * What a screen reader is told, apart from the list: a message the agent finished, a change in the
 * delivery of a note, and the end of the run. The list itself stays quiet (`aria-live="off"`), so
 * streaming text and tool output are not read out. Nothing is announced for what was there when the
 * log opened. Returns the text for a polite live region.
 */
export function useAnnouncements(
  rows: readonly ChatRow[],
  working: boolean,
  live: boolean,
  loaded: boolean,
): string {
  const { t } = useTranslation();
  const [text, setText] = useState('');
  const told = useRef<{
    messages: Set<number>;
    stages: Map<string, NoteStage>;
    live: boolean;
  } | null>(null);
  const queue = useRef<string[]>([]);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `t` changes with the language only.
  useEffect(() => {
    if (!loaded) return;
    const last = rows.length - 1;
    const finished = (index: number) => index < last || !working;
    const first = told.current === null;
    told.current ??= { messages: new Set(), stages: new Map(), live };
    const state = told.current;
    const news: string[] = [];
    rows.forEach((row, index) => {
      if (row.type === 'message' && finished(index) && !state.messages.has(row.key)) {
        state.messages.add(row.key);
        news.push(t('runLog.announceAgent', { text: snippet(row.text) }));
      } else if (row.type === 'bubble' && row.stage !== 'sending') {
        const before = state.stages.get(row.key);
        state.stages.set(row.key, row.stage);
        if (before !== undefined && before !== row.stage) {
          news.push(
            t('runLog.announceNote', {
              text: snippet(row.text),
              stage: t(`runLog.noteStage.${row.stage}`),
            }),
          );
        }
      }
    });
    if (state.live && !live) news.push(t('runLog.announceEnded'));
    state.live = live;
    if (first || news.length === 0) return;
    queue.current.push(...news);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => {
      setText(queue.current.join(' '));
      queue.current = [];
    }, DEBOUNCE_MS);
  }, [rows, working, live, loaded]);

  useEffect(() => () => clearTimeout(timer.current), []);
  return text;
}
