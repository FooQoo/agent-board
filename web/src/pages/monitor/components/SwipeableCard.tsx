import { Trash2Icon } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { CardGestureOptions } from '@/shared/lib/gesture/useCardGesture';
import { SwipeRow, type SwipeRowTile } from '@/shared/ui/swipe-row/SwipeRow';
import { type MonitorSection, SECTION_ICONS } from './MonitorSectionHeader';
import { swipeActions, type SwipeTile } from '../model/lanes';

import './monitor-lanes.css';

export interface SwipeableCardProps
  extends Omit<CardGestureOptions, 'disabled' | 'leftWidth' | 'rightWidth'> {
  taskId: number;
  /** The lane the card is in; a swipe offers the lanes beside it. */
  lane: MonitorSection;
  /** A lane tile was tapped; the parent moves the card. */
  onMove: (target: MonitorSection) => void;
  /** The trash tile was tapped; the parent opens the archive confirmation. */
  onArchive: () => void;
  /** A Todo card can go back to the Backlog: nobody has started it. Defaults to true. */
  canReturn?: boolean;
  /** The card is in a lane that is not on screen. */
  inactive?: boolean;
  children: ReactNode;
}

/**
 * Wraps a monitor card with what a finger does to it. Holding the card for a moment chooses it
 * (a focus ring shows); after that, a swipe to the left on it slides it left and shows the lane on
 * the right and the archive, and a swipe to the right shows the lane on the left. Each tile grows
 * from a dot as the card slides. The card itself is the child, so it keeps its own taps (the title
 * opens the details). While tiles are showing, a tap on the card closes them instead.
 */
export function SwipeableCard({
  taskId,
  lane,
  onMove,
  onArchive,
  canReturn,
  inactive,
  children,
  ...gesture
}: SwipeableCardProps) {
  const { t } = useTranslation();
  const actions = swipeActions(lane, canReturn);

  const tile = (target: SwipeTile): SwipeRowTile => {
    if (target === 'archive')
      return {
        id: 'archive',
        target: 'archive',
        danger: true,
        label: t('monitor.lanes.archiveTask', { id: taskId }),
        icon: <Trash2Icon aria-hidden="true" />,
        onClick: onArchive,
      };
    const Icon = SECTION_ICONS[target];
    return {
      id: target,
      target,
      label: t('monitor.lanes.moveTask', { id: taskId, lane: t(`column.${target}`) }),
      icon: <Icon aria-hidden="true" />,
      onClick: () => onMove(target),
    };
  };

  return (
    <SwipeRow
      left={actions.left.map(tile)}
      right={actions.right.map(tile)}
      itemKey={taskId}
      disabled={inactive}
      // Two tiles take a third of a phone's width: a sliding card would hide its number and title.
      narrows
      {...gesture}
    >
      {children}
    </SwipeRow>
  );
}
