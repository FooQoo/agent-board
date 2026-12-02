import { LayersIcon } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import type { ProjectResourceResult } from '../../../features/projects/model/projectResource';
import type { Epic, EpicTaskCounts as Counts } from '../../../shared/api/contracts';
import { EpicBadge } from '../../../features/epics/label/EpicBadge';
import { ListPane } from '../../../shared/ui/list-pane/ListPane';
import { EpicTaskCounts } from '../../../features/epics/summary/EpicTaskCounts';
import { EpicCompleteMark } from '../../../features/epics/summary/EpicCompleteMark';
import { RowButton } from '@/shared/ui/row-button';
import '../epics.css';

export interface EpicListProps {
  /** The epics of the project, or `undefined` while the board has not been read. */
  epics: Epic[] | undefined;
  /** Each epic's counts, from the same snapshot as `epics`. */
  counts: Record<string, Counts>;
  status: ProjectResourceResult<unknown>['status'];
  fetchFailed: boolean;
  selectedId: string | null;
  onSelect: (id: string | null) => void;
  onRetry: () => void;
  layoutRef?: (node: HTMLElement | null) => void;
}

/** Every epic of the project in ID order, with its task counts. Selecting one opens its details beside the list. */
export function EpicList({
  epics,
  counts,
  status,
  fetchFailed,
  selectedId,
  onSelect,
  onRetry,
  layoutRef,
}: EpicListProps) {
  const { t } = useTranslation();
  const rows = [...(epics ?? [])].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
  const rowButtons = useRef(new Map<string, HTMLButtonElement>());
  const previousSelected = useRef(selectedId);

  // Closing the details moves focus back to the row they belong to; otherwise focus is lost with the panel.
  useEffect(() => {
    const previous = previousSelected.current;
    previousSelected.current = selectedId;
    if (selectedId === null && previous !== null) rowButtons.current.get(previous)?.focus();
  }, [selectedId]);

  return (
    <ListPane
      className="epic-list"
      title={t('epics.title')}
      countText={t('epics.count', { count: rows.length })}
      description={t('epics.description')}
      status={status}
      fetchFailed={fetchFailed}
      onRetry={onRetry}
      layoutRef={layoutRef}
      empty={{
        icon: <LayersIcon aria-hidden="true" />,
        title: t('epics.empty'),
      }}
      hasRows={rows.length > 0}
      listLabel={t('epics.heading')}
      loadError={t('epics.loadError')}
      refreshError={t('epics.refreshError')}
    >
      {rows.map((epic) => (
        <div className="epic-row" role="listitem" key={epic.id}>
          <RowButton
            ref={(node) => {
              if (node) rowButtons.current.set(epic.id, node);
              else rowButtons.current.delete(epic.id);
            }}
            type="button"
            aria-pressed={selectedId === epic.id}
            onClick={() => onSelect(selectedId === epic.id ? null : epic.id)}
          >
            <span className="epic-row__top">
              <span className="epic-row__tags">
                <EpicBadge epic={epic} className="epic-row__badge" icon={false} />
                {epic.draft !== null && <span className="card__draft">{t('draft.label')}</span>}
                <EpicCompleteMark counts={counts[epic.id]} />
              </span>
              <span className="epic-row__total">
                {counts[epic.id] === undefined
                  ? '—'
                  : t('epics.total', { count: counts[epic.id]?.total ?? 0 })}
              </span>
            </span>
            <span className="epic-row__main">
              <span className="epic-row__name" title={epic.name}>
                {epic.name}
              </span>
              <EpicTaskCounts counts={counts[epic.id]} />
            </span>
          </RowButton>
        </div>
      ))}
    </ListPane>
  );
}
