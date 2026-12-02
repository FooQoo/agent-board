import { ChevronDownIcon } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { ChoiceSurface, type ChoiceOption } from '@/shared/ui/choice-surface';
import { useNarrowViewport } from '../../../shared/lib/viewport/useNarrowViewport';
import type { PendingSave } from '../../../shared/ui/editor/planField';
import type { EpicVersionResult, VersionChoice } from '../api/versions';
import { sortVersions } from '../model/order';
import './versions.css';

export interface EpicPlanFieldProps {
  release: string | null;
  versions: readonly string[];
  disabled?: boolean;
  /** Plans every task of the epic that is not done for the choice (the server skips the rest). */
  apply: (choice: VersionChoice) => Promise<EpicVersionResult>;
  /** Reports the pending change: the editor runs it when it saves. `null` for "No change". */
  onPending: (pending: PendingSave | null) => void;
  draft?: string | null;
  onDraftChange?: (draft: string | null) => void;
}

// Controls and versions have disjoint values, so a version may be named anything.
const KEEP = 'c:keep';
const NONE = 'c:none';
const RELEASE = 'c:release';

function choiceOf(key: string): VersionChoice | null {
  if (key === KEEP) return null;
  if (key === NONE) return { choice: 'unset' };
  if (key === RELEASE) return { choice: 'release' };
  return { choice: 'named', version: key.slice(2) };
}

/**
 * The planned version of an epic's tasks, inside the epic's editor: no change (the default), none,
 * the release version, or a version of the list. Saving the editor plans every task of the epic that
 * is not done for that choice. The choice is taken when it is made, so a later update of the board
 * cannot change what Save applies; a single task is changed afterwards in its own editor.
 */
export function EpicPlanField({
  release,
  versions,
  disabled = false,
  apply,
  onPending,
  draft = null,
  onDraftChange,
}: EpicPlanFieldProps) {
  const { t } = useTranslation();
  const [key, setKey] = useState(draft ?? KEEP);
  const applyRef = useRef(apply);
  applyRef.current = apply;
  useEffect(() => {
    const choice = choiceOf(key);
    onPending(choice === null ? null : async () => void (await applyRef.current(choice)));
  }, [key, onPending]);
  const [open, setOpen] = useState(false);
  const narrow = useNarrowViewport();
  const named = sortVersions(versions.filter((version) => version !== release));
  const labels = new Map<string, string>([
    [KEEP, t('versions.bulk.noChange')],
    [
      RELEASE,
      release === null
        ? t('versions.bulk.releaseUnset')
        : t('versions.bulk.release', { version: release }),
    ],
    [NONE, t('versions.detail.none')],
  ]);
  const shown = labels.get(key) ?? key.slice(2);
  const options: ChoiceOption[] = [
    { value: KEEP, label: labels.get(KEEP) ?? '' },
    {
      value: RELEASE,
      label: labels.get(RELEASE) ?? '',
      disabled: release === null,
      hint: release === null ? t('versions.detail.releaseUnsetHint') : undefined,
    },
    ...named.map((version) => ({ value: `v:${version}`, label: version })),
    { value: NONE, label: labels.get(NONE) ?? '' },
  ];
  const titleId = 'ver-epic-plan-title';
  const choose = (next: string) => {
    setKey(next);
    onDraftChange?.(next === KEEP ? null : next);
    setOpen(false);
  };
  return (
    <section className="ver-epic-plan" aria-labelledby={titleId}>
      <h3 className="sr-only" id={titleId}>
        {t('versions.bulk.title')}
      </h3>
      <p className="ver-note">{t('versions.bulk.note')}</p>
      <Button
        type="button"
        variant="outline"
        className="ver-select"
        disabled={disabled}
        aria-haspopup="dialog"
        aria-label={`${t('versions.bulk.target')}: ${shown}`}
        data-changed={key !== KEEP}
        onClick={() => setOpen(true)}
      >
        <span className="ver-select__value">{shown}</span>
        <ChevronDownIcon aria-hidden="true" />
      </Button>
      {open && (
        <ChoiceSurface
          kind={narrow ? 'sheet' : 'dialog'}
          title={t('versions.bulk.target')}
          closeLabel={t('dialog.close')}
          exclusive={false}
          value={key}
          options={options}
          onChoose={choose}
          onClose={() => setOpen(false)}
        />
      )}
    </section>
  );
}
