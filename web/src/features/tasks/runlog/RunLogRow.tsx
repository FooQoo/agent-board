import { memo } from 'react';
import { AssistantMessage, NoteBubble, StatusLine } from './ChatMessage';
import { RunSeparator } from './RunSeparator';
import { ToolGroup } from './ToolGroup';
import type { ChatRow } from './noteDelivery';

/** The key a row is known by: unique among the rows, and the same while the row grows. */
export function rowKey(row: ChatRow): string {
  return row.type === 'bubble' ? row.key : `${row.type[0]}${row.key}`;
}

/**
 * One row of the conversation. Memoized: a row draws again only when its own object, or what the
 * reader opened in it, changes.
 */
export const RunLogRow = memo(function RunLogRow({
  row,
  opened,
  streaming,
  running,
  onToggle,
  onRetry,
  onDiscard,
}: {
  row: ChatRow;
  /** The keys the reader opened, for a tool group. */
  opened: ReadonlySet<string>;
  /** This is the message still being written. */
  streaming: boolean;
  /** This is the tool group the agent is still working on. */
  running: boolean;
  onToggle: (key: string) => void;
  onRetry?: (localId: string) => void;
  onDiscard?: (localId: string) => void;
}) {
  switch (row.type) {
    case 'message':
      return <AssistantMessage seq={row.key} text={row.text} ts={row.ts} streaming={streaming} />;
    case 'bubble':
      return <NoteBubble bubble={row} onRetry={onRetry} onDiscard={onDiscard} />;
    case 'status':
      return <StatusLine event={row.event} />;
    case 'run':
      return <RunSeparator event={row.event} running={row.running === true} />;
    case 'tools':
      return (
        <ToolGroup
          groupId={row.key}
          entries={row.entries}
          hasError={row.hasError}
          running={running}
          opened={opened}
          onToggle={onToggle}
        />
      );
  }
});
