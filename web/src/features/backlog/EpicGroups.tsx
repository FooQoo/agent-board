import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import {
  type EpicGroup,
  type Groupable,
  groupByEpic,
  groupState,
  toggleGroup,
} from './epicSelection';
import { RowButton } from '@/shared/ui/row-button';
import './epic-groups.css';

/**
 * The selection of the Backlog as a table: each epic is one merged cell on the left that spans the
 * rows of its cards. The cell only groups: it shows no epic name, only a three-state check and a thin
 * edge in the epic color (grey for the cards without an epic). The cell is the only control of an
 * epic: pressing it, or the card, picks the whole epic or clears it, and the epic's cards have no
 * check of their own. The cards without an epic keep an individual check.
 */
export function EpicGroups<T>({
  items,
  read,
  picked,
  onPick,
  row,
}: {
  items: readonly T[];
  read: (item: T) => Groupable;
  picked: readonly number[];
  /** The picked cards after the cell was pressed. */
  onPick: (next: number[]) => void;
  /** Draws one card row. `inEpic` cards have no check of their own; `toggleEpic` picks or clears their epic. */
  row: (item: T, epic: { inEpic: boolean; toggleEpic: () => void }) => ReactNode;
}) {
  const { t } = useTranslation();
  const set = new Set(picked);
  const groups = groupByEpic(items, read);
  return (
    <div className="epic-groups">
      {groups.map((group: EpicGroup<T>) => {
        const state = groupState(group, read, set);
        return (
          <section key={group.key ?? ''} className="epic-group" data-state={state}>
            <RowButton
              type="button"
              role="checkbox"
              aria-checked={state === 'all' ? true : state === 'some' ? 'mixed' : false}
              aria-label={
                group.key === null
                  ? t('backlog.epicGroup.selectNoEpic')
                  : t('backlog.epicGroup.selectEpic', { epic: group.key })
              }
              className="epic-group__cell"
              data-state={state}
              data-lane-ignore=""
              style={{
                gridRow: `1 / span ${group.items.length}`,
                ...(group.color ? { '--epic-edge': group.color } : {}),
              }}
              onClick={() => onPick(toggleGroup(group, read, set))}
            >
              <span className="epic-group__mark" aria-hidden="true">
                {state === 'all' ? '✓' : state === 'some' ? '–' : ''}
              </span>
            </RowButton>
            {group.items.map((item) => (
              <div key={read(item).id} className="epic-group__row">
                {row(item, {
                  inEpic: group.key !== null,
                  toggleEpic: () => onPick(toggleGroup(group, read, set)),
                })}
              </div>
            ))}
          </section>
        );
      })}
    </div>
  );
}
