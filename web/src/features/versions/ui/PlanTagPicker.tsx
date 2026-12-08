import { ChevronDownIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { usePlanProject } from './PlanContext';
import { PlanSheetHost, type PlanSheetRequest, useOpenPlanSheet } from './PlanSheetHost';
import { VersionTag, showsVersionTag } from './VersionTag';
import './versions.css';

type PlanTagPickerProps = PlanSheetRequest & { disabled?: boolean };

/**
 * The planned version in the phone's card detail: the card's tag in a chooser button, which opens a
 * bottom sheet with the same rows as the PC editor's picker. The sheet is the nearest
 * `PlanSheetHost`'s: opening it closes the card detail, and choosing a row saves it at once, over
 * the value the tag showed (see `PlanSheetHost`). A screen without planning provides no versions,
 * and a project that has never used versions shows no tag, so neither draws anything.
 */
export function PlanTagPicker(props: PlanTagPickerProps) {
  const open = useOpenPlanSheet();
  // Outside a host (a story, a test) the picker brings its own.
  if (open === null) {
    return (
      <PlanSheetHost>
        <PlanTagButton {...props} />
      </PlanSheetHost>
    );
  }
  return <PlanTagButton {...props} />;
}

function PlanTagButton({ planned, disabled = false, onSave }: PlanTagPickerProps) {
  const { t } = useTranslation();
  const project = usePlanProject();
  const open = useOpenPlanSheet();
  if (project === null || open === null || !showsVersionTag(planned, project)) return null;
  const shown = planned ?? t('versions.tag.none');
  return (
    <Button
      type="button"
      variant="outline"
      size="s"
      className="picker-button ver-tag-pick"
      disabled={disabled}
      aria-haspopup="dialog"
      aria-label={`${t('versions.detail.title')}: ${shown}`}
      // The sheet's top is a drag area: a press on the tag is not a drag.
      onPointerDown={(event) => event.stopPropagation()}
      onClick={() => open({ planned, onSave })}
    >
      <VersionTag planned={planned} release={project.release} />
      <ChevronDownIcon aria-hidden="true" className="picker-button__chevron" />
    </Button>
  );
}
