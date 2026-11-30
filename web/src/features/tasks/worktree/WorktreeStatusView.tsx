import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import type { WorktreeRow } from './worktreeApi';
import './worktree.css';

/** The states in which a person may remove the worktree: no run holds it and none is preparing it. */
export function isRemovable(row: WorktreeRow): boolean {
  return (
    row.mode === 'worktree' &&
    (row.state === 'ready' || row.state === 'retained' || row.state === 'failed')
  );
}

/** Whether the card has anything to say about its workspace. */
export function hasWorktreeLine(row: WorktreeRow | null, waitingForSlot: boolean): boolean {
  if (waitingForSlot) return true;
  if (!row) return false;
  return row.mode === 'shared' || row.state !== 'removed';
}

/**
 * Where a card's run works: its own git worktree (branch, state, and that it runs in parallel
 * with other cards), or the project folder it shares, with why. A card that waits for a session
 * slot says so. A person can remove a worktree that no run holds.
 */
export function WorktreeStatusView({
  row,
  waitingForSlot,
  removing = false,
  compact = false,
  onRemove,
}: {
  row: WorktreeRow | null;
  waitingForSlot: boolean;
  removing?: boolean;
  compact?: boolean;
  onRemove: () => void;
}) {
  const { t, i18n } = useTranslation();
  if (!hasWorktreeLine(row, waitingForSlot)) return null;
  const own = row?.mode === 'worktree' && row.state !== 'removed' ? row : null;
  const shared = row?.mode === 'shared' ? row : null;
  const until =
    own?.state === 'retained' && own.retainedUntil !== null
      ? new Date(own.retainedUntil * 1000).toLocaleDateString(i18n.language)
      : null;
  return (
    <section className="worktree" data-compact={compact} aria-label={t('worktree.heading')}>
      {own && (
        <>
          <div className="worktree__line">
            <span className="worktree__label">{t('worktree.branch')}</span>
            <code className="worktree__branch" title={own.baseRef ? `← ${own.baseRef}` : undefined}>
              {own.branch}
            </code>
            <span className="worktree__state" data-state={own.state}>
              {t(`worktree.state.${own.state}`)}
            </span>
            {isRemovable(own) && (
              <Button
                type="button"
                size="s"
                variant="outline"
                className="worktree__remove"
                disabled={removing}
                onPointerDown={(event) => event.stopPropagation()}
                onClick={onRemove}
              >
                {removing ? t('worktree.removing') : t('worktree.remove')}
              </Button>
            )}
          </div>
          <p className="worktree__note">{t('worktree.parallel')}</p>
          {own.reason && (own.state === 'retained' || own.state === 'failed') && (
            <p className="worktree__note">{own.reason}</p>
          )}
          {until && <p className="worktree__note">{t('worktree.removedAfter', { date: until })}</p>}
        </>
      )}
      {shared && (
        <>
          <p className="worktree__note">{t('worktree.shared')}</p>
          {shared.reason && (
            <p className="worktree__note">{t('worktree.sharedWhy', { reason: shared.reason })}</p>
          )}
        </>
      )}
      {waitingForSlot && (
        <p className="worktree__note" role="status">
          {t('worktree.waitingSlot')}
        </p>
      )}
    </section>
  );
}
