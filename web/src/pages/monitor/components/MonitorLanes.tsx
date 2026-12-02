import { type RefObject, useEffect, useRef, useState } from 'react';
import { ArchiveXIcon, ListChecksIcon } from 'lucide-react';
import { BacklogSheet } from '../../../features/backlog/BacklogSheet';
import { useLaneSelection } from '../../../features/backlog/useSelection';
import { movingIds } from '../../../features/backlog/epicSelection';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import type { MonitorTask as MonitorTaskModel, MonitorViewProps } from '../contracts';
import { useLaneCarousel } from '../hooks/useLaneCarousel';
import { useLaneOverscroll } from '../hooks/useLaneOverscroll';
import {
  type PullState,
  REFRESHING_HEIGHT,
  usePullToRefresh,
} from '@/shared/lib/gesture/usePullToRefresh';
import { LANES, type RevealSide } from '../model/lanes';
import type { MonitorSection } from './MonitorSectionHeader';
import { BulkArchiveTile } from './BulkArchiveTile';
import { SelectModeTile } from './SelectModeTile';
import { MonitorPickList } from './MonitorPickList';
import { MonitorTask } from './MonitorTask';
import { PullIndicator } from '@/shared/ui/pull/PullIndicator';
import { SwipeableCard } from './SwipeableCard';
import './monitor-lanes.css';

export type LaneItems = Record<MonitorSection, MonitorTaskModel[]>;

export interface MonitorLanesProps {
  /** The cards of each lane, already in the order they are shown. */
  lanes: LaneItems;
  /** The lane on screen. The screen owns it, so the tab bar and the swipes agree. */
  lane: MonitorSection;
  onLaneChange: (lane: MonitorSection) => void;
  /** A lane tile of a card was tapped: the screen asks for the move confirmation. */
  onMove: (item: MonitorTaskModel, target: MonitorSection) => void;
  /** The archive button of a card was tapped: the screen asks for the archive confirmation. */
  onArchive: (item: MonitorTaskModel) => void;
  onOpenDetail?: MonitorViewProps['onOpenDetail'];
  onOpenAnswer?: (item: MonitorTaskModel) => void;
  /**
   * The picked Done cards were archived. Resolves with whether every card was archived, which ends the
   * selection mode. Swiping left on the last lane (Done) past its end, or the button after its cards,
   * starts the selection with every done card picked; while the swipe goes, the lane follows the finger
   * and uncovers a tile. Without it neither is offered.
   */
  onArchiveSelected?: (ids: number[]) => Promise<boolean>;
  archiveBusy?: boolean;
  /**
   * The Backlog cards were picked and sent to Todo. Returns whether the send started without a
   * confirmation, which ends the selection mode. Without it the Backlog lane offers no selection.
   */
  onSend?: (ids: number[]) => boolean;
  sendBusy?: boolean;
  id?: string;
  /** The tab bar: its marker follows the slide between lanes. */
  tabsRef?: RefObject<HTMLElement | null>;
  /** A story's still picture: this card has its left-swipe tiles showing. */
  previewRevealed?: number;
  /** A story's still picture: the Done lane is dragged left this far (px), showing the tile. */
  previewBulkDrag?: number;
  /** Pulling a lane down from its top refreshes; without this the lanes cannot be pulled. */
  onRefresh?: () => void;
  /** The refresh the person asked for is running. */
  refreshing?: boolean;
  /** A story's still picture: the lane on screen shows this pull state. */
  previewPull?: Exclude<PullState, 'idle'>;
}

const keyOf = (item: MonitorTaskModel) => `${item.projectId}:${item.task.id}`;

/**
 * The phone monitor's lanes: one lane on screen, the other two beside it in a carousel. Tabs and a
 * sideways swipe anywhere move it. A card held for a moment is chosen and shows a focus
 * ring; a later swipe on it slides it left to show the lane on the right and the archive, or right
 * to show the lane on the left. A swipe to the left past the Done lane asks for the bulk archive, and the lane follows the finger to show an Archive all tile. Nothing here writes: every action is a callback.
 */
export function MonitorLanes({
  lanes,
  lane,
  onLaneChange,
  onMove,
  onArchive,
  onOpenDetail,
  onOpenAnswer,
  onArchiveSelected,
  archiveBusy = false,
  onSend,
  sendBusy = false,
  id,
  tabsRef,
  previewRevealed,
  previewBulkDrag,
  onRefresh,
  refreshing,
  previewPull,
}: MonitorLanesProps) {
  const { t } = useTranslation();
  const [revealed, setRevealed] = useState<{ id: number; side: RevealSide } | null>(
    previewRevealed === undefined ? null : { id: previewRevealed, side: 'right' },
  );

  // The card a hold chose: it shows a focus ring, and a sideways swipe on it opens its tiles.
  const [armed, setArmed] = useState<number | null>(previewRevealed ?? null);

  const selection = useLaneSelection(lanes.backlog.map((item) => item.task.id));
  // Entering the Done lane's selection picks every done card; a person unpicks the ones to keep.
  const doneSelection = useLaneSelection(
    lanes.done.map((item) => item.task.id),
    { preselect: true },
  );
  const canSelect = onSend !== undefined && lanes.backlog.length > 0;
  // A send brings the rest of each picked card's epic along: the sheet counts every card that moves.
  const moving = movingIds(
    lanes.backlog.map((item) => item.task),
    selection.picked,
  );
  const send = (ids: number[]) => {
    if (onSend?.(ids)) selection.leave();
  };
  const archive = async (ids: number[]) => {
    if (await onArchiveSelected?.(ids)) doneSelection.leave();
  };

  const changeLane = (next: MonitorSection) => {
    setRevealed(null);
    setArmed(null);
    onLaneChange(next);
  };
  const carousel = useLaneCarousel(lane, changeLane, tabsRef);
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const viewport = (node: HTMLDivElement | null) => {
    viewportRef.current = node;
    carousel(node);
  };
  const last = LANES[LANES.length - 1];
  const canBulk = onArchiveSelected !== undefined && lanes.done.length > 0;
  const doneRef = useRef<HTMLElement | null>(null);
  const bulk = useLaneOverscroll(
    doneRef,
    lane === last && canBulk && !doneSelection.selecting,
    doneSelection.enter,
  );
  const bulkOffset = previewBulkDrag === undefined ? bulk.offset : -previewBulkDrag;
  // The mirror of the Done lane's gesture: a swipe to the right past the Backlog's start is a shortcut for the
  // Select cards button at the foot of the lane. It starts the selection mode with nothing picked.
  const backlogRef = useRef<HTMLElement | null>(null);
  const pickAll = useLaneOverscroll(
    backlogRef,
    lane === 'backlog' && canSelect && !selection.selecting,
    selection.enter,
    1,
  );
  const pull = usePullToRefresh({
    container: viewportRef,
    scroller: (root) =>
      root.querySelector<HTMLElement>(`[data-lane="${lane}"] .monitor-lane__scroll`),
    onRefresh,
    refreshing,
  });
  const shown =
    previewPull === undefined
      ? pull
      : { state: previewPull, offset: previewPull === 'refreshing' ? REFRESHING_HEIGHT : 40 };

  // A tap anywhere outside the chosen card lets it go and closes its tiles.
  useEffect(() => {
    if (armed === null) return;
    const close = (event: PointerEvent) => {
      if (!(event.target as Element).closest(`[data-swipe-card="${armed}"]`)) {
        setArmed(null);
        setRevealed(null);
      }
    };
    document.addEventListener('pointerdown', close, true);
    return () => document.removeEventListener('pointerdown', close, true);
  }, [armed]);

  // Leaving the Backlog lane (a tab, a swipe) ends the selection mode and takes the sheet down.
  const { selecting, leave } = selection;
  useEffect(() => {
    if (lane !== 'backlog' && selecting) leave();
  }, [lane, selecting, leave]);
  // The same for the Done lane's selection.
  const { selecting: archiving, leave: leaveArchive } = doneSelection;
  useEffect(() => {
    if (lane !== 'done' && archiving) leaveArchive();
  }, [lane, archiving, leaveArchive]);

  // With every lane empty, the phone shows the desktop board's guidance (same text and classes as BoardMessage, which this layer cannot import) in place of a lane's line.
  const boardEmpty = LANES.every((name) => lanes[name].length === 0);

  return (
    <>
      <div ref={viewport} id={id} className="monitor-lanes">
        <div className="monitor-lanes__track">
          {LANES.map((name) => {
            const items = lanes[name];
            const laneEmpty = items.length === 0;
            const isLast = name === last;
            const picker = name === 'backlog' ? selection : name === 'done' ? doneSelection : null;
            // The two end lanes follow an overscroll swipe: Done to the left, the Backlog to the right.
            const edge = isLast ? bulk : name === 'backlog' ? pickAll : null;
            const edgeOffset = isLast ? bulkOffset : pickAll.offset;
            return (
              <section
                key={name}
                ref={isLast ? doneRef : name === 'backlog' ? backlogRef : undefined}
                {...(edge ? edge.handlers : {})}
                onClickCapture={edge?.onClickCapture}
                className="monitor-lane"
                role="tabpanel"
                aria-labelledby={`lane-tab-${name}`}
                data-lane={name}
                inert={name !== lane}
              >
                <div
                  className="monitor-lane__scroll"
                  data-dragging={edge?.dragging || undefined}
                  style={edge ? { transform: `translate3d(${edgeOffset}px, 0, 0)` } : undefined}
                >
                  {name === lane && <PullIndicator state={shown.state} offset={shown.offset} />}
                  {laneEmpty ? (
                    boardEmpty && name === lane ? (
                      <div className="board-message board-message--empty">
                        <p className="board-message__title">{t('board.empty')}</p>
                        <p className="board-message__sub">{t('board.emptyHint')}</p>
                      </div>
                    ) : (
                      <p className="monitor-empty">{t(`monitor.empty.${name}`)}</p>
                    )
                  ) : picker?.selecting ? (
                    <MonitorPickList items={items} lane={name} picker={picker} moving={moving} />
                  ) : (
                    items.map((item) => (
                      <SwipeableCard
                        key={keyOf(item)}
                        taskId={item.task.id}
                        lane={name}
                        onMove={(target) => {
                          setRevealed(null);
                          onMove(item, target);
                        }}
                        canReturn={item.task.agentStatus === 'idle'}
                        inactive={name !== lane}
                        revealed={revealed?.id === item.task.id ? revealed.side : null}
                        armed={armed === item.task.id}
                        onArm={() => {
                          setRevealed(null);
                          setArmed(item.task.id);
                        }}
                        onRevealChange={(side) =>
                          setRevealed(side === null ? null : { id: item.task.id, side })
                        }
                        onArchive={() => onArchive(item)}
                      >
                        <MonitorTask
                          item={item}
                          section={name}
                          onOpenDetail={onOpenDetail}
                          onOpenAnswer={onOpenAnswer}
                        />
                      </SwipeableCard>
                    ))
                  )}
                  {name === 'backlog' && canSelect && !selection.selecting && (
                    <Button
                      type="button"
                      variant="outline"
                      size="l"
                      className="monitor-lane__bulk"
                      data-lane-ignore=""
                      onClick={selection.enter}
                    >
                      <ListChecksIcon aria-hidden="true" />
                      {t('backlog.selectCards')}
                    </Button>
                  )}
                  {/* Room under the last card for the selection sheet that stands over the lane's foot. */}
                  {picker?.selecting && (
                    <div className="monitor-lane__sheet-room" aria-hidden="true" />
                  )}
                  {name === 'done' && canBulk && !doneSelection.selecting && (
                    <Button
                      type="button"
                      variant="outline"
                      size="l"
                      className="monitor-lane__bulk"
                      data-lane-ignore=""
                      onClick={doneSelection.enter}
                    >
                      <ArchiveXIcon aria-hidden="true" />
                      {t('monitor.lanes.bulkArchive')}
                    </Button>
                  )}
                </div>
                {isLast && canBulk && <BulkArchiveTile offset={bulkOffset} />}
                {name === 'backlog' && canSelect && <SelectModeTile offset={pickAll.offset} />}
              </section>
            );
          })}
        </div>
      </div>
      {canSelect && (
        <BacklogSheet
          open={selection.selecting}
          count={moving.length}
          busy={sendBusy}
          onCancel={selection.leave}
          onSend={() => send(selection.picked)}
        />
      )}
      {onArchiveSelected !== undefined && (
        <BacklogSheet
          action="archive"
          open={doneSelection.selecting}
          count={doneSelection.picked.length}
          busy={archiveBusy}
          onCancel={doneSelection.leave}
          onSend={() => void archive(doneSelection.picked)}
        />
      )}
    </>
  );
}
