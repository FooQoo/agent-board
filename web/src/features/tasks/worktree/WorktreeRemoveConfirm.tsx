import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { DialogActions } from '@/shared/ui/dialog-actions';
import { Surface } from '../../../shared/ui/surface/Surface';
import type { WorktreeInspection } from './worktreeApi';
import './worktree.css';

const SHOWN = 10;

function Listed({ lines }: { lines: string[] }) {
  const { t } = useTranslation();
  return (
    <ul className="worktree-confirm__list">
      {lines.slice(0, SHOWN).map((line) => (
        <li key={line}>{line}</li>
      ))}
      {lines.length > SHOWN && <li>{t('worktree.more', { count: lines.length - SHOWN })}</li>}
    </ul>
  );
}

/**
 * The confirmation before a worktree is removed: what would be lost (uncommitted changes), and
 * the commits that are not published and stay on the branch. Keep and Remove are equal buttons.
 */
export function WorktreeRemoveConfirm({
  kind,
  task,
  branch,
  inspection,
  busy,
  error,
  onConfirm,
  onCancel,
}: {
  kind: 'dialog' | 'sheet';
  task: { id: number; title: string };
  branch: string;
  inspection: WorktreeInspection;
  busy: boolean;
  /** The server's reason when the removal failed; empty for none. */
  error: string | null;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const lossless = inspection.changes.length === 0 && inspection.unpublishedCommits.length === 0;
  return (
    <Surface
      kind={kind}
      title={t('worktree.confirmTitle')}
      closeLabel={t('worktree.close')}
      onClose={() => !busy && onCancel()}
      dismissible={!busy}
      footer={
        <DialogActions>
          <Button type="button" variant="outline" disabled={busy} onClick={onCancel}>
            {t('worktree.keep')}
          </Button>
          <Button type="button" variant="destructive" disabled={busy} onClick={onConfirm}>
            {busy ? t('worktree.removing') : t('worktree.confirm')}
          </Button>
        </DialogActions>
      }
    >
      <p>{t('worktree.confirmBody', { id: task.id, title: task.title })}</p>
      {lossless && <p>{t('worktree.nothingLost')}</p>}
      {inspection.changes.length > 0 && (
        <>
          <p className="worktree-confirm__heading">{t('worktree.changesHeading')}</p>
          <Listed lines={inspection.changes} />
        </>
      )}
      {inspection.unpublishedCommits.length > 0 && (
        <>
          <p className="worktree-confirm__heading">{t('worktree.commitsHeading', { branch })}</p>
          <Listed lines={inspection.unpublishedCommits} />
        </>
      )}
      {error !== null && <p role="alert">{error || t('worktree.failed')}</p>}
    </Surface>
  );
}
