import { ChevronDownIcon, ChevronRightIcon, LoaderIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Badge } from '@/shared/ui/badge';
import { Button } from '@/shared/ui/button';
import type { ChatItem } from './conversationModel';

type Section = Extract<ChatItem, { type: 'subagent' }>;

/** The key under which an open section is kept (in the same set as the open tool groups). */
export const sectionKey = (key: number) => `s${key}`;

/** How a subagent's work went: it is still going, or its report says DONE or FAILED. */
export type SectionOutcome = 'running' | 'done' | 'failed' | 'ended';

export function outcomeOf(section: Section): SectionOutcome {
  const result = section.result?.result;
  if (!section.result || !result) return 'running';
  if (result.isError || /^\s*FAILED\b/m.test(result.output)) return 'failed';
  if (/^\s*DONE\b/m.test(result.output)) return 'done';
  return 'ended';
}

/** The card's title from a description like `Card #12: add the column`. */
function titleOf(section: Section): string {
  const input = section.call.tool?.input ?? '';
  return input.replace(/^\s*Card #\d+\s*[:：-]?\s*/, '');
}

function startedAt(ts: string | undefined): string | null {
  if (!ts) return null;
  const date = new Date(ts);
  if (Number.isNaN(date.getTime())) return null;
  return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

const VARIANT = {
  running: 'default',
  done: 'secondary',
  failed: 'destructive',
  ended: 'muted',
} as const;

/**
 * The work of one card of an epic's run, as one section of the epic's log: the card's number, its
 * title, when it began, and how it ended. The subagent's own messages and tool calls are folded
 * under it and open on request, so the log reads as a list of cards.
 */
export function SubagentSection({
  row,
  opened,
  onToggle,
  body,
}: {
  row: Section;
  opened: ReadonlySet<string>;
  onToggle: (key: string) => void;
  /** The folded work; drawn only while the section is open. */
  body: () => ReactNode;
}) {
  const { t } = useTranslation();
  const open = opened.has(sectionKey(row.key));
  const outcome = outcomeOf(row);
  const cardId = row.call.tool?.cardId;
  const label =
    cardId === undefined ? t('runLog.subagent.work') : t('runLog.subagent.card', { id: cardId });
  const title = titleOf(row);
  const time = startedAt(row.call.ts);
  const panel = `section-${row.key}`;
  return (
    <section
      className="min-w-0 rounded-md border border-border bg-card text-[13px]"
      data-seq={row.key}
      data-kind="subagent"
      data-card={cardId}
      data-outcome={outcome}
    >
      <Button
        type="button"
        variant="ghost"
        size="s"
        className="h-auto w-full min-w-0 flex-wrap justify-start gap-x-2 gap-y-1 px-2 py-1.5 text-left font-normal"
        aria-expanded={open}
        aria-controls={panel}
        onClick={() => onToggle(sectionKey(row.key))}
      >
        {open ? <ChevronDownIcon aria-hidden="true" /> : <ChevronRightIcon aria-hidden="true" />}
        <span className="shrink-0 font-semibold text-foreground">{label}</span>
        <span className="min-w-0 flex-1 basis-40 break-words text-foreground">{title}</span>
        {time && <span className="shrink-0 text-xs text-muted-foreground">{time}</span>}
        <Badge variant={VARIANT[outcome]} className="shrink-0">
          {outcome === 'running' && (
            <LoaderIcon aria-hidden="true" className="animate-spin motion-reduce:animate-none" />
          )}
          {t(`runLog.subagent.${outcome}`)}
        </Badge>
      </Button>
      {open && (
        <div id={panel} className="flex flex-col gap-2 border-t border-border px-3 py-2">
          {row.nested.length === 0 ? (
            <p className="m-0 text-xs text-muted-foreground">{t('runLog.subagent.empty')}</p>
          ) : (
            body()
          )}
        </div>
      )}
    </section>
  );
}
