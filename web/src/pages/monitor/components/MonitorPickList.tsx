import { useTranslation } from 'react-i18next';
import { Checkbox } from '@/shared/ui/checkbox';
import { EpicGroups } from '../../../features/backlog/EpicGroups';
import { pickedEpics } from '../../../features/backlog/epicSelection';
import { SelectionSummary } from '../../../features/backlog/SelectionSummary';
import type { LaneSelection } from '../../../features/backlog/useSelection';
import type { MonitorTask as MonitorTaskModel } from '../contracts';
import type { MonitorSection } from './MonitorSectionHeader';
import { MonitorTask } from './MonitorTask';

const keyOf = (item: MonitorTaskModel) => `${item.projectId}:${item.task.id}`;

/**
 * The cards of a lane in its selection mode on the phone. The Backlog (the send) groups them by epic
 * in a table and says how many cards will move, counting the rest of each picked card's epic; the
 * Done lane (the archive) lists them as they are.
 */
export function MonitorPickList({
  items,
  lane,
  picker,
  moving,
}: {
  items: MonitorTaskModel[];
  lane: MonitorSection;
  picker: LaneSelection;
  /** The Backlog cards that move: the picked ones and the siblings that go with them. */
  moving: number[];
}) {
  const { t } = useTranslation();
  const row = (item: MonitorTaskModel, toggleEpic?: () => void) => (
    <div
      key={keyOf(item)}
      className="monitor-pick-row"
      data-epic-card={toggleEpic ? '' : undefined}
    >
      {/* The cards of an epic have no check: the epic's cell picks them all. */}
      {!toggleEpic && (
        <Checkbox
          className="monitor-pick-row__check"
          checked={picker.picked.includes(item.task.id)}
          aria-label={t('backlog.selectCard', { id: item.task.id })}
          onCheckedChange={() => picker.toggle(item.task.id)}
        />
      )}
      {/* A tap on the card picks it (or its epic); the details are not opened while picking. */}
      <div
        className="monitor-pick-row__card"
        data-picked={picker.picked.includes(item.task.id) ? '' : undefined}
        onClickCapture={(event) => {
          event.preventDefault();
          event.stopPropagation();
          if (toggleEpic) toggleEpic();
          else picker.toggle(item.task.id);
        }}
      >
        <MonitorTask item={item} section={lane} />
      </div>
    </div>
  );
  if (lane !== 'backlog') return <>{items.map((item) => row(item))}</>;
  return (
    <>
      <SelectionSummary
        count={moving.length}
        epics={pickedEpics(
          items.map((item) => item.task),
          picker.picked,
        )}
      />
      <EpicGroups
        items={items}
        read={(item) => item.task}
        picked={picker.picked}
        onPick={picker.set}
        row={(item, { inEpic, toggleEpic }) => row(item, inEpic ? toggleEpic : undefined)}
      />
    </>
  );
}
