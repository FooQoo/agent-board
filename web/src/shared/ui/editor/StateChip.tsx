import { FilePenIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Badge } from '@/shared/ui/badge';
import './preview-states.css';

/**
 * The draft state next to the title of the editor dialog, while the dialog holds the draft lock;
 * pass it as the `badge` of `EditorShell`.
 */
export function StateChip() {
  const { t } = useTranslation();
  return (
    <Badge variant="accent" data-kind="draft">
      <FilePenIcon aria-hidden="true" />
      {t('editor.draft')}
    </Badge>
  );
}
