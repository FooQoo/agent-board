import { ChevronDownIcon } from 'lucide-react';
import { useCallback, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/shared/ui/popover';
import { RadioGroup } from '@/shared/ui/radio-group';
import type { PendingSave } from '../../../shared/ui/editor/planField';
import { PlannedVersionChangedError, type VersionChoice } from '../api/versions';
import { sortVersions } from '../model/order';
import { OptionRow } from './Options';
import './versions.css';

// Controls and versions have disjoint values, so a version may be named anything.
const NONE = 'c:none';

export interface PlannedVersionPickerProps {
  taskId: number;
  /** The planned version the page shows; `null` when none. */
  planned: string | null;
  release: string | null;
  versions: readonly string[];
  disabled?: boolean;
  /**
   * Saves the choice over the value shown (`expected`). Rejects with `PlannedVersionChangedError`
   * when the task has another planned version now.
   */
  onSave: (choice: VersionChoice, expected: string | null) => Promise<unknown>;
  /** Reads the board again; called when the task changed under the picker. */
  onRefetch?: () => void;
  /** Reports the pending change: the editor runs it when it saves. `null` when nothing differs. */
  onPending: (pending: PendingSave | null) => void;
  draft?: string | null;
  onDraftChange?: (draft: string | null) => void;
}

/** What the saved state looks like among the rows. */
function savedKey(planned: string | null): string {
  return planned === null ? NONE : `v:${planned}`;
}

export function choiceOf(key: string): VersionChoice {
  if (key === NONE) return { choice: 'unset' };
  return { choice: 'named', version: key.slice(2) };
}

type Notice = { kind: 'failed' } | { kind: 'conflict'; version: string | null };

/**
 * The planned version of one task, inside the task's editor, chosen with the same select as the
 * header's version filter: a version of the list (the release version is one of them, marked with a
 * star) or none. The choice is saved with the editor, over the value this shows.
 * When the task changed meanwhile the save is refused, the newer value is reported and the board is
 * read again; the choice is never written silently, and the person decides again.
 */
export function PlannedVersionPicker({
  taskId,
  planned,
  release,
  versions,
  disabled = false,
  onSave,
  onRefetch,
  onPending,
  draft = null,
  onDraftChange,
}: PlannedVersionPickerProps) {
  const { t } = useTranslation();
  const [pick, setPick] = useState<string | null>(draft);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [open, setOpen] = useState(false);
  const saved = savedKey(planned);
  const value = pick ?? saved;
  // The release version and the version the task has are listed even when the project's list lacks them.
  const extra = [release, planned].filter(
    (version): version is string => version !== null && !versions.includes(version),
  );
  const rows = sortVersions([...versions, ...extra]);
  const shown = value === NONE ? t('versions.tag.none') : value.slice(2);

  // The pending change saves over the value the person saw when choosing. When the task changed
  // meanwhile the save is refused and the newer value is reported; the change is then armed again
  // over that newer value, so only a second, deliberate save replaces it.
  const report = useCallback(
    (key: string | null, expected: string | null) =>
      onPending(
        key === null
          ? null
          : async () => {
              try {
                await onSave(choiceOf(key), expected);
                setPick(null);
                onDraftChange?.(null);
              } catch (cause) {
                if (cause instanceof PlannedVersionChangedError) {
                  setNotice({ kind: 'conflict', version: cause.current });
                  onRefetch?.();
                  report(key, cause.current);
                } else setNotice({ kind: 'failed' });
                throw cause;
              }
            },
      ),
    [onPending, onSave, onRefetch, onDraftChange],
  );

  const choose = (next: string) => {
    const key = next === saved ? null : next;
    setPick(key);
    onDraftChange?.(key);
    setNotice(null);
    setOpen(false);
    report(key, planned);
  };

  const titleId = `ver-picker-${taskId}`;
  return (
    <section className="ver-picker" aria-labelledby={titleId}>
      <h3 className="ver-picker__title" id={titleId}>
        {t('versions.detail.title')}
      </h3>
      <Popover open={open} onOpenChange={setOpen}>
        <PopoverTrigger asChild>
          <Button
            type="button"
            variant="outline"
            className="ver-select"
            disabled={disabled}
            aria-label={`${t('versions.detail.title')}: ${shown}`}
            data-changed={pick !== null}
          >
            <span className="ver-select__value">{shown}</span>
            <ChevronDownIcon aria-hidden="true" />
          </Button>
        </PopoverTrigger>
        <PopoverContent align="start" className="ver-select-pop">
          <RadioGroup
            value={value}
            onValueChange={choose}
            className="ver-options ver-head-list"
            aria-labelledby={titleId}
          >
            {rows.map((version) => (
              <OptionRow
                key={version}
                value={`v:${version}`}
                checked={value === `v:${version}`}
                label={version}
                mark={release === version ? '\u2605' : undefined}
                markLabel={release === version ? t('versions.header.markRelease') : undefined}
              />
            ))}
            <OptionRow value={NONE} checked={value === NONE} label={t('versions.tag.none')} />
          </RadioGroup>
        </PopoverContent>
      </Popover>
      {notice?.kind === 'conflict' && (
        <p className="ver-error" role="alert">
          {notice.version === null
            ? t('versions.detail.conflictNone')
            : t('versions.detail.conflict', { version: notice.version })}
        </p>
      )}
      {notice?.kind === 'failed' && (
        <p className="ver-error" role="alert">
          {t('versions.detail.failed')}
        </p>
      )}
    </section>
  );
}
