import { ChevronDownIcon } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ChoiceSurface } from '@/shared/ui/choice-surface';
import { PlannedVersionChangedError, type VersionChoice } from '../api/versions';
import { usePlanProject } from './PlanContext';
import { choiceOf, planOptions, savedKey } from './PlannedVersionPicker';
import { VersionTag, showsVersionTag } from './VersionTag';
import './versions.css';

type Notice = { kind: 'failed' } | { kind: 'conflict'; version: string | null };

/**
 * The planned version in the phone's card detail: the card's tag as a button, which opens a bottom
 * sheet with the same rows as the PC editor's picker. Choosing a row saves it at once, over the
 * value the tag showed. When the task changed meanwhile nothing is written, the newer value is
 * reported, and the person chooses again. A screen without planning provides no versions, and a
 * project that has never used versions shows no tag, so neither draws anything.
 */
export function PlanTagPicker({
  planned,
  disabled = false,
  onSave,
}: {
  /** The planned version the card shows; `null` when none. */
  planned: string | null;
  disabled?: boolean;
  /**
   * Saves the choice over the value shown (`expected`). Rejects with `PlannedVersionChangedError`
   * when the task has another planned version now.
   */
  onSave: (choice: VersionChoice, expected: string | null) => Promise<unknown>;
}) {
  const { t } = useTranslation();
  const project = usePlanProject();
  const [open, setOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);
  if (project === null || !showsVersionTag(planned, project)) return null;

  const choose = async (key: string) => {
    setOpen(false);
    if (key === savedKey(planned)) return;
    setNotice(null);
    setSaving(true);
    try {
      await onSave(choiceOf(key), planned);
    } catch (cause) {
      setNotice(
        cause instanceof PlannedVersionChangedError
          ? { kind: 'conflict', version: cause.current }
          : { kind: 'failed' },
      );
    } finally {
      setSaving(false);
    }
  };

  const shown = planned ?? t('versions.tag.none');
  return (
    <>
      <button
        type="button"
        className="ver-tag-pick"
        disabled={disabled || saving}
        aria-haspopup="dialog"
        aria-busy={saving || undefined}
        aria-label={`${t('versions.detail.title')}: ${shown}`}
        // The sheet's top is a drag area: a press on the tag is not a drag.
        onPointerDown={(event) => event.stopPropagation()}
        onClick={() => setOpen(true)}
      >
        <VersionTag planned={planned} release={project.release} />
        <ChevronDownIcon aria-hidden="true" className="ver-tag-pick__chevron" />
      </button>
      {open && (
        <ChoiceSurface
          kind="sheet"
          title={t('versions.detail.title')}
          closeLabel={t('dialog.close')}
          exclusive={false}
          value={savedKey(planned)}
          options={planOptions(project.versions, project.release, planned, t)}
          onChoose={(key) => void choose(key)}
          onClose={() => setOpen(false)}
        />
      )}
      {notice !== null && (
        <p className="ver-error ver-tag-pick__notice" role="alert">
          {notice.kind === 'failed'
            ? t('versions.detail.failed')
            : notice.version === null
              ? t('versions.detail.pickConflictNone')
              : t('versions.detail.pickConflict', { version: notice.version })}
        </p>
      )}
    </>
  );
}
