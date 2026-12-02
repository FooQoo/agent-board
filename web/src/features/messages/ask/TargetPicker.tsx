import { SearchIcon } from 'lucide-react';
import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Input } from '@/shared/ui/input';
import { CardStatus } from './CardStatus';
import { isPickable, matchesPickerQuery, orderPickerTasks, type PickerTask } from './pickerTasks';
import { RowButton } from '@/shared/ui/row-button';
import './target.css';

function Row({
  task,
  picked,
  onPick,
}: {
  task: PickerTask;
  picked: boolean;
  onPick: (task: PickerTask) => void;
}) {
  const { t } = useTranslation();
  const pickable = isPickable(task);
  return (
    <li>
      <RowButton
        type="button"
        className="ask-target__row"
        aria-pressed={picked}
        disabled={!pickable}
        onClick={() => onPick(task)}
      >
        <span className="ask-target__id">#{task.id}</span>
        <span className="ask-target__text">
          <span className="ask-target__title">{task.title}</span>
          <span className="ask-target__meta">
            <CardStatus task={task} />
            {!pickable && <span>· {t('askAi.targetDone')}</span>}
          </span>
        </span>
      </RowButton>
    </li>
  );
}

/** The picker body: a search field and one row per card. Choosing a row picks it at once. */
export function TargetPicker({
  tasks,
  picked,
  onPick,
}: {
  tasks: readonly PickerTask[];
  picked: number | null;
  onPick: (task: PickerTask) => void;
}) {
  const { t } = useTranslation();
  const [query, setQuery] = useState('');
  const shown = useMemo(
    () => orderPickerTasks(tasks).filter((task) => matchesPickerQuery(task, query)),
    [tasks, query],
  );
  return (
    <>
      <div className="ask-target__search">
        <SearchIcon aria-hidden="true" />
        <Input
          type="search"
          autoComplete="off"
          aria-label={t('askAi.targetSearch')}
          placeholder={t('askAi.targetSearch')}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
      </div>
      <ul className="ask-target__list" aria-label={t('askAi.targetTitle')}>
        {shown.length === 0 && <li className="ask-target__empty">{t('askAi.targetNone')}</li>}
        {shown.map((task) => (
          <Row key={task.id} task={task} picked={picked === task.id} onPick={onPick} />
        ))}
      </ul>
    </>
  );
}
