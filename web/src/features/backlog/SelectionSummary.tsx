import { useTranslation } from 'react-i18next';

/** How many epic names the line spells out before it says "+N". */
const NAMED = 2;

/**
 * The one line at the top of the Backlog lane in the selection mode: how many cards will move, and
 * which epics move as a whole.
 */
export function SelectionSummary({ count, epics }: { count: number; epics: readonly string[] }) {
  const { t } = useTranslation();
  const shown = epics.slice(0, NAMED).join(', ');
  const rest = epics.length - NAMED;
  return (
    <p className="epic-summary" role="status" data-empty={count === 0 || undefined}>
      {count === 0
        ? t('backlog.epicGroup.nothing')
        : epics.length === 0
          ? t('backlog.epicGroup.willMove', { count })
          : t('backlog.epicGroup.willMoveEpic', {
              count,
              epics:
                rest > 0 ? t('backlog.epicGroup.andMore', { names: shown, count: rest }) : shown,
            })}
    </p>
  );
}
