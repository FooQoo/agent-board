import { useEffect, useRef } from 'react';
import { linkKey, type ResultLinkTarget } from '../../../shared/lib/result-link/resultLink';
import type { MonitorDetailTab, MonitorTask } from '../contracts';

/**
 * A notification link opens its task's drawer on the results or history tab once the list has the
 * task, and only once per link, so closing the drawer is not undone. An older question link opens
 * the card's drawer: the board keeps no questions to show.
 */
export function useResultLinkDrawer(
  tasks: readonly MonitorTask[],
  resultLink: ResultLinkTarget | null,
  show: (item: MonitorTask, tab: MonitorDetailTab) => void,
) {
  const opened = useRef<string | null>(null);
  const linked =
    resultLink === null ? undefined : tasks.find((item) => item.task.id === resultLink.taskId);
  useEffect(() => {
    if (resultLink === null) {
      // The link ended (the drawer was closed): the same link may open the task again.
      opened.current = null;
      return;
    }
    const key = `${linked?.projectId ?? ''}:${linkKey(resultLink)}`;
    if (opened.current === key || linked === undefined) return;
    opened.current = key;
    show(linked, resultLink.tab === 'question' ? 'description' : resultLink.tab);
  }, [resultLink, linked, show]);
}
