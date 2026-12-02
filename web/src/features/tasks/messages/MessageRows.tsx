import { type RefObject, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import type { Message } from '@/shared/data/api/contracts';
import {
  type PullState,
  REFRESHING_HEIGHT,
  usePullToRefresh,
} from '@/shared/lib/gesture/usePullToRefresh';
import { useSwipePages } from '@/shared/lib/gesture/useSwipePages';
import { PullIndicator } from '@/shared/ui/pull/PullIndicator';
import { countMessages, type MessageKindTab, type MessageTab } from './model/messages';
import { Rows, rowsOf } from './MessageRowList';
import { SummaryList } from './SummaryList';
import type { SettledMessages } from './useSettledMessages';
import type { SummariesController } from './useSummaries';
import { RowButton } from '@/shared/ui/row-button';

const KIND_TABS: readonly MessageTab[] = ['fromAi', 'fromYou'];
const ALL_TABS: readonly MessageTab[] = ['fromAi', 'fromYou', 'summary'];

/**
 * The two tabs' rows side by side: a sideways swipe moves to the other tab, and the tab marker
 * follows the finger. A tap on a row, a vertical scroll and the sheet's own drag are left alone.
 */
function SwipeRows({
  messages,
  tab,
  tabs,
  onTabChange,
  onOpen,
  tabsRef,
  summaries,
  settled,
  variant,
  onOpenResult,
}: {
  messages: readonly Message[];
  tab: MessageTab;
  tabs: readonly MessageTab[];
  onTabChange: (tab: MessageTab) => void;
  onOpen: (message: Message) => void;
  tabsRef: RefObject<HTMLElement | null>;
  summaries?: SummariesController;
  settled?: Record<MessageKindTab, SettledMessages>;
  variant: 'dialog' | 'sheet';
  onOpenResult?: (scrollTop: number) => void;
}) {
  const viewportRef = useSwipePages(tabs, tab, onTabChange, {
    progressTarget: tabsRef,
    progressVar: '--tab-progress',
    ignore: () => Boolean(window.getSelection()?.toString()),
  });
  return (
    <div
      className="message-list__viewport"
      ref={viewportRef}
      data-base-ui-swipe-ignore=""
      onPointerDown={(event) => event.stopPropagation()}
      onPointerMove={(event) => event.stopPropagation()}
      onPointerUp={(event) => event.stopPropagation()}
      onPointerCancel={(event) => event.stopPropagation()}
      onTouchStart={(event) => event.stopPropagation()}
      onTouchMove={(event) => event.stopPropagation()}
      onTouchEnd={(event) => event.stopPropagation()}
      onTouchCancel={(event) => event.stopPropagation()}
    >
      <div className="message-list__track">
        {tabs.map((id) => (
          <div
            key={id}
            className="message-list__page"
            role="tabpanel"
            aria-hidden={id !== tab}
            inert={id !== tab}
          >
            {id === 'summary' ? (
              summaries && (
                <SummaryList controller={summaries} variant={variant} onOpenResult={onOpenResult} />
              )
            ) : (
              <Rows
                rows={rowsOf(messages, id)}
                onOpen={onOpen}
                variant={variant}
                settled={settled?.[id]}
                active={id === tab}
              />
            )}
          </div>
        ))}
      </div>
    </div>
  );
}

/** The list of open messages in two tabs; the tabs also switch by a sideways swipe. */
export function MessageList({
  messages,
  tab,
  onTabChange,
  onOpen,
  swipe = false,
  summaries,
  settled,
  kind = 'dialog',
  onRefresh,
  refreshing,
  previewPull,
  onOpenResult,
}: {
  messages: readonly Message[];
  tab: MessageTab;
  onTabChange: (tab: MessageTab) => void;
  /** A summary result was opened in the page (the list closes). */
  onOpenResult?: (scrollTop: number) => void;
  /** A question or a request was chosen. */
  onOpen: (message: Message) => void;
  /** Switches the tabs by a sideways swipe (the phone sheet and the PC modal). */
  swipe?: boolean;
  /** The periodic summaries; with them the list has a third tab. */
  summaries?: SummariesController;
  /** The finished messages of each tab, read on as the list scrolls, and the set-aside; without them only the open ones are listed. */
  settled?: Record<MessageKindTab, SettledMessages>;
  /** A modal on the PC (trash button beside each summary) or a phone sheet (swipe to trash). */
  kind?: 'dialog' | 'sheet';
  /** Pulling the list down from its top refreshes; without this the list cannot be pulled. */
  onRefresh?: () => void;
  /** The refresh the person asked for is running. */
  refreshing?: boolean;
  /** A story's still picture: the list shows this pull state. */
  previewPull?: Exclude<PullState, 'idle'>;
}) {
  const { t } = useTranslation();
  const listRef = useRef<HTMLDivElement>(null);
  const pull = usePullToRefresh({
    container: listRef,
    scroller: (root) => root.closest<HTMLElement>('.surface__body'),
    onRefresh,
    refreshing,
  });
  const shown =
    previewPull === undefined
      ? pull
      : { state: previewPull, offset: previewPull === 'refreshing' ? REFRESHING_HEIGHT : 40 };
  const tabsRef = useRef<HTMLDivElement>(null);
  const tabs: { id: MessageTab; label: string }[] = [
    { id: 'fromAi', label: t('messages.list.tabFromAi') },
    { id: 'fromYou', label: t('messages.list.tabFromYou') },
    ...(summaries ? [{ id: 'summary' as const, label: t('messages.summary.tab') }] : []),
  ];
  const tabIds = summaries ? ALL_TABS : KIND_TABS;
  // A tab counts what waits: an answer no AI took in yet is listed but not counted.
  const count = {
    ...countMessages(messages),
    summary: summaries?.summaries.length ?? 0,
  };
  return (
    <div className="message-list" ref={listRef}>
      <div
        className="message-tabs"
        data-swipe={swipe || undefined}
        data-tabs={tabs.length}
        ref={tabsRef}
        role="tablist"
        aria-label={t('messages.list.tabs')}
      >
        {tabs.map((item) => (
          <RowButton
            key={item.id}
            type="button"
            role="tab"
            className="message-tabs__tab"
            aria-selected={item.id === tab}
            onClick={() => onTabChange(item.id)}
          >
            {item.label}
            <strong>{count[item.id]}</strong>
          </RowButton>
        ))}
      </div>
      <PullIndicator state={shown.state} offset={shown.offset} />
      {swipe ? (
        <SwipeRows
          messages={messages}
          tab={tab}
          tabs={tabIds}
          onTabChange={onTabChange}
          onOpen={onOpen}
          tabsRef={tabsRef}
          summaries={summaries}
          settled={settled}
          variant={kind}
          onOpenResult={onOpenResult}
        />
      ) : tab === 'summary' ? (
        summaries && (
          <SummaryList controller={summaries} variant={kind} onOpenResult={onOpenResult} />
        )
      ) : (
        <Rows
          rows={rowsOf(messages, tab)}
          onOpen={onOpen}
          variant={kind}
          settled={settled?.[tab]}
        />
      )}
    </div>
  );
}
