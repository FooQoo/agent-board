import {
  AlertCircleIcon,
  ChevronDownIcon,
  ChevronRightIcon,
  LoaderIcon,
  WrenchIcon,
} from 'lucide-react';
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { Badge } from '@/shared/ui/badge';
import { Button } from '@/shared/ui/button';
import type { ToolEntry } from './conversationModel';

/** How many lines of a tool's output show before it is collapsed. */
export const COLLAPSED_LINES = 6;

/** The first `max` lines of `text`, and how many lines it has in all, without splitting all of it. */
function previewOf(text: string, max: number): { preview: string; lines: number } {
  let lines = 1;
  let cut = -1;
  for (let i = text.indexOf('\n'); i !== -1; i = text.indexOf('\n', i + 1)) {
    lines++;
    if (lines === max + 1) cut = i;
  }
  return { preview: cut === -1 ? text : text.slice(0, cut), lines };
}

/** The key under which an open group is kept, and the one for an output opened in full. */
export const groupKey = (key: number) => `g${key}`;
export const outputKey = (seq: number) => `o${seq}`;

function Output({
  entry,
  full,
  onToggle,
}: {
  entry: ToolEntry;
  full: boolean;
  onToggle: (key: string) => void;
}) {
  const { t } = useTranslation();
  const result = entry.result?.result;
  const output = result?.output ?? '';
  const { preview, lines } = useMemo(() => previewOf(output, COLLAPSED_LINES), [output]);
  if (!result || !entry.result) return null;
  const long = lines > COLLAPSED_LINES;
  const key = outputKey(entry.result.seq);
  return (
    <div
      className={
        result.isError
          ? 'mt-1 rounded-md border border-destructive bg-card px-2 py-1.5'
          : 'mt-1 rounded-md border border-border bg-card px-2 py-1.5'
      }
    >
      {result.isError && (
        <span className="inline-flex items-center gap-1 text-xs font-medium text-destructive">
          <AlertCircleIcon aria-hidden="true" className="size-3.5" />
          {t('runLog.toolError')}
        </span>
      )}
      <div role="group" aria-label={t('runLog.toolOutput')}>
        <pre className="m-0 overflow-x-auto text-xs leading-[1.45] break-words whitespace-pre-wrap">
          {full || !long ? output : preview}
        </pre>
      </div>
      {long && (
        <Button
          type="button"
          variant="ghost"
          size="s"
          className="mt-1 h-auto gap-1 px-1 py-0.5 text-xs text-primary"
          aria-expanded={full}
          onClick={() => onToggle(key)}
        >
          {full ? <ChevronDownIcon aria-hidden="true" /> : <ChevronRightIcon aria-hidden="true" />}
          {full ? t('runLog.showLess') : t('runLog.showAll', { lines })}
        </Button>
      )}
      {result.truncated && (
        <p className="mt-1 mb-0 text-[11px] text-muted-foreground">
          {t('runLog.outputCut', { bytes: result.totalBytes })}
        </p>
      )}
    </div>
  );
}

function summaryOf(entries: readonly ToolEntry[]): string {
  const names: string[] = [];
  for (const entry of entries) {
    const name = entry.call?.tool?.name;
    if (name && !names.includes(name)) names.push(name);
  }
  return names.join(', ');
}

/**
 * The tool calls between two messages, as one compact line that opens on request: the calls and what
 * they returned. A group with a failed call says so on its line, so it is seen while closed.
 */
export function ToolGroup({
  groupId,
  entries,
  hasError,
  running,
  opened,
  onToggle,
}: {
  groupId: number;
  entries: readonly ToolEntry[];
  hasError: boolean;
  /** The agent is still at work on the last call of this group. */
  running: boolean;
  /** The keys the reader opened: this group (`groupKey`) and outputs shown in full (`outputKey`). */
  opened: ReadonlySet<string>;
  onToggle: (key: string) => void;
}) {
  const { t } = useTranslation();
  const open = opened.has(groupKey(groupId));
  const only = entries.length === 1 ? entries[0] : undefined;
  const label = only?.call?.tool
    ? only.call.tool.name
    : t('runLog.toolCalls', { count: entries.length });
  const detail = only?.call?.tool ? only.call.tool.input : summaryOf(entries);
  const panel = `tools-${groupId}`;
  return (
    <div className="min-w-0 text-[13px]" data-seq={groupId}>
      <Button
        type="button"
        variant="ghost"
        size="s"
        className="h-auto w-full min-w-0 justify-start gap-1.5 px-1.5 py-1 text-left font-normal text-muted-foreground"
        aria-expanded={open}
        aria-controls={panel}
        onClick={() => onToggle(groupKey(groupId))}
      >
        {open ? <ChevronDownIcon aria-hidden="true" /> : <ChevronRightIcon aria-hidden="true" />}
        {running ? (
          <LoaderIcon aria-hidden="true" className="animate-spin motion-reduce:animate-none" />
        ) : (
          <WrenchIcon aria-hidden="true" />
        )}
        <span className="shrink-0 font-semibold text-foreground">{label}</span>
        <code className="min-w-0 flex-1 truncate text-xs">{detail}</code>
        {hasError && (
          <Badge variant="destructive" className="shrink-0">
            <AlertCircleIcon aria-hidden="true" />
            {t('runLog.toolError')}
          </Badge>
        )}
      </Button>
      {open && (
        <div id={panel} className="mt-1 flex flex-col gap-2 border-l border-border pl-3">
          {entries.map((entry) => {
            const seq = entry.call?.seq ?? entry.result?.seq ?? 0;
            const resultSeq = entry.result?.seq;
            return (
              <div key={seq} className="min-w-0">
                {entry.call?.tool && (
                  <div className="flex min-w-0 items-baseline gap-1.5 text-muted-foreground">
                    <span className="shrink-0 font-semibold text-foreground">
                      {entry.call.tool.name}
                    </span>
                    <code className="min-w-0 flex-1 truncate text-xs">{entry.call.tool.input}</code>
                  </div>
                )}
                {entry.call?.tool?.inputTruncated && (
                  <p className="mt-1 mb-0 text-[11px] text-muted-foreground">
                    {t('runLog.inputCut')}
                  </p>
                )}
                <Output
                  entry={entry}
                  full={resultSeq !== undefined && opened.has(outputKey(resultSeq))}
                  onToggle={onToggle}
                />
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
