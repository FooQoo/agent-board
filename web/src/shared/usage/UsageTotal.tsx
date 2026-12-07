import { useTranslation } from 'react-i18next';
import type { Usage } from './types';
import { useUsageText } from './useUsageText';

/**
 * One usage, quietly: the label, the token total with the cost the provider reported, the split by
 * kind of token, and a note when some runs reported nothing. A null usage reads "Not recorded".
 */
export function UsageTotal({
  label,
  usage,
  heading = false,
}: {
  label: string;
  usage: Usage | null;
  /** The one total of a section: its text is a little larger than a part of it. */
  heading?: boolean;
}) {
  const { t } = useTranslation();
  const text = useUsageText();
  const all = usage ? usage.recordedAttempts + usage.unrecordedAttempts : 0;
  return (
    <div className="min-w-0" data-usage-total>
      <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
        <span className="text-xs text-muted-foreground">{label}</span>
        <span
          className={
            heading
              ? 'min-w-0 break-words text-sm font-medium text-foreground'
              : 'min-w-0 break-words text-xs text-foreground'
          }
        >
          {usage ? text.headline(usage) : t('usage.notRecorded')}
        </span>
      </div>
      {usage && text.split(usage) !== '' && (
        <p className="m-0 break-words text-xs text-muted-foreground">{text.split(usage)}</p>
      )}
      {usage && usage.unrecordedAttempts > 0 && (
        <p className="m-0 break-words text-xs text-muted-foreground">
          {t('usage.unrecordedNote', { count: usage.unrecordedAttempts, all })}
        </p>
      )}
    </div>
  );
}
