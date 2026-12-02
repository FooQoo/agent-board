import { TagIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { cn } from '@/shared/lib/classnames/utils';
import { Badge } from '@/shared/ui/badge';

/**
 * The planned version of a card, in a slot of its own: a tag, marked when it is the project's
 * release version, and a dashed "unplanned" tag when the card has none.
 */
export function VersionTag({
  planned,
  release,
  className = '',
}: {
  planned: string | null;
  release: string | null;
  className?: string;
}) {
  const { t } = useTranslation();
  const kind = planned === null ? 'none' : planned === release ? 'release' : 'other';
  return (
    <Badge
      variant={kind === 'release' ? 'accent' : kind === 'none' ? 'muted' : 'outline'}
      // The version name stays whole; the mark wraps below it when the card is too narrow.
      className={cn(
        'ver-tag h-auto min-h-[22px] max-w-full whitespace-normal py-0.5',
        kind === 'none' && 'border-dashed',
        className,
      )}
      data-kind={kind}
    >
      <TagIcon aria-hidden="true" />
      <span className="whitespace-nowrap">{planned ?? t('versions.tag.none')}</span>
      {kind === 'release' && <span className="ver-tag__mark">{t('versions.tag.release')}</span>}
    </Badge>
  );
}

/**
 * Whether a card of this project shows the tag. A project that has never used versions shows none,
 * so its cards stay as they were; a planned card always shows its version.
 */
export function showsVersionTag(
  planned: string | null,
  project: { versions: readonly string[]; release: string | null },
): boolean {
  return planned !== null || project.versions.length > 0 || project.release !== null;
}
