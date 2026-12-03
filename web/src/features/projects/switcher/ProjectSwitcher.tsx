import { useState } from 'react';
import { ChevronDownIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { ChoiceSurface } from '@/shared/ui/choice-surface';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from '@/shared/ui/dropdown-menu';
import type { Project, ProjectId } from '../../../shared/api/contracts';
import { switchModal } from '../../../shared/lib/modals/modalSwitch';
import { useNarrowViewport } from '../../../shared/lib/viewport/useNarrowViewport';

export interface ProjectSwitcherProps {
  projects: Project[];
  /** The project whose board is shown; `null` or an unknown ID means no project is chosen. */
  activeProjectId: ProjectId | null;
  /** Card forms and confirmations are open, so the project cannot change. */
  disabled?: boolean;
  /** Called with the ID of the chosen project. */
  onSelect: (projectId: ProjectId) => void;
  /** Include an all-projects choice for read-only monitor scopes. */
  allProjects?: boolean;
  allProjectsLabel?: string;
}

/**
 * The project name in the header, listing all projects: a single-choice dropdown menu below the
 * button on the PC board, a bottom sheet on a phone. Choosing a project closes the list and switches
 * the board. On the PC the menu's keyboard handling, typeahead and screen-edge placement are Radix's,
 * as in the other header menus. Long names are cut visually only, so the full name stays in the
 * accessible name and the tooltip.
 */
export function ProjectSwitcher({
  projects,
  activeProjectId,
  disabled = false,
  onSelect,
  allProjects = false,
  allProjectsLabel = 'All Projects',
}: ProjectSwitcherProps) {
  const { t } = useTranslation();
  const narrow = useNarrowViewport();
  const [open, setOpen] = useState(false);
  const all = allProjects && activeProjectId === 'all';
  const active = projects.find((project) => project.id === activeProjectId) ?? null;
  const empty = projects.length === 0;
  const label = all
    ? allProjectsLabel
    : empty
      ? t('project.none')
      : (active?.name ?? t('project.choose'));
  const value = all ? 'all' : (active?.id ?? null);

  if (!narrow)
    return (
      <DropdownMenu>
        <DropdownMenuTrigger asChild disabled={disabled || empty}>
          <Button
            type="button"
            variant="outline"
            size="m"
            className="project-switcher"
            title={active?.name}
          >
            <span className="project-switcher__name">{label}</span>
            <ChevronDownIcon aria-hidden="true" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent>
          <DropdownMenuLabel>{t('project.menuLabel')}</DropdownMenuLabel>
          <DropdownMenuRadioGroup
            value={value ?? ''}
            onValueChange={(next) => onSelect(next as ProjectId)}
          >
            {allProjects && (
              <DropdownMenuRadioItem value="all">{allProjectsLabel}</DropdownMenuRadioItem>
            )}
            {projects.map((project) => (
              <DropdownMenuRadioItem key={project.id} value={project.id} title={project.name}>
                <span className="menu__name">{project.name}</span>
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </DropdownMenuContent>
      </DropdownMenu>
    );

  return (
    <>
      <Button
        type="button"
        variant="outline"
        size="s"
        className="project-switcher"
        disabled={disabled || empty}
        title={active?.name}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => switchModal(() => setOpen(true))}
      >
        <span className="project-switcher__name">{label}</span>
        <ChevronDownIcon aria-hidden="true" />
      </Button>
      {open && (
        <ChoiceSurface
          kind="sheet"
          title={t('project.menuLabel')}
          closeLabel={t('dialog.close')}
          value={value}
          options={[
            ...(allProjects ? [{ value: 'all', label: allProjectsLabel }] : []),
            ...projects.map((project) => ({
              value: project.id,
              label: project.name,
              title: project.name,
            })),
          ]}
          onChoose={(next) => {
            setOpen(false);
            onSelect(next as ProjectId);
          }}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  );
}
