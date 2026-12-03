import { HashIcon } from 'lucide-react';
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { IconLabel } from '@/shared/ui/icon-label';
import { keepFocusOnPress } from '@/shared/ui/keepFocus';
import { Popover, PopoverContent, PopoverTrigger } from '@/shared/ui/popover';
import { Surface } from '../../../shared/ui/surface/Surface';
import type { PickerTask } from './pickerTasks';
import { TargetPicker } from './TargetPicker';

/**
 * The "Card" button of the Ask AI composer. On the board it opens a popover above the button, on a
 * phone a bottom sheet over the composer; both hold the same picker. Choosing a row picks the card
 * and closes the picker. The button keeps reading "Card": the chosen card shows above the toolbar.
 */
export function PickTarget({
  kind,
  tasks,
  picked,
  disabled,
  onPick,
}: {
  kind: 'dialog' | 'sheet';
  tasks: readonly PickerTask[];
  picked: number | null;
  disabled?: boolean;
  onPick: (task: PickerTask) => void;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  // The popover is drawn inside the composer's own dialog: a portal to the page body would sit
  // outside the dialog's focus trap and its scroll lock, so the list could not be scrolled.
  const [container, setContainer] = useState<HTMLElement | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const openPicker = (next: boolean) => {
    if (next) setContainer(button.current?.closest<HTMLElement>('[role="dialog"]') ?? null);
    setOpen(next);
  };
  const body = (
    <TargetPicker
      tasks={tasks}
      picked={picked}
      onPick={(task) => {
        onPick(task);
        setOpen(false);
      }}
    />
  );
  const trigger = (
    <Button
      ref={button}
      type="button"
      variant="ghost"
      disabled={disabled}
      aria-haspopup="dialog"
      aria-expanded={open}
      // A press must not blur the text field: on a touch screen that closes the keyboard and moves the
      // button before the tap's click arrives (see `keepFocusOnPress`).
      {...keepFocusOnPress}
      onClick={kind === 'sheet' ? () => openPicker(true) : undefined}
    >
      <IconLabel icon={HashIcon}>{t('askAi.target')}</IconLabel>
    </Button>
  );
  if (kind === 'sheet') {
    // A second sheet over the composer: both are Radix dialogs, so the composer's focus trap and its
    // outside-click handling pause while this one is on top and resume when it closes.
    return (
      <>
        {trigger}
        {open && (
          <Surface
            kind="sheet"
            exclusive={false}
            title={t('askAi.targetTitle')}
            closeLabel={t('dialog.close')}
            onClose={() => setOpen(false)}
            className="ask-target-sheet"
            returnFocusTo={() => button.current}
          >
            {body}
          </Surface>
        )}
      </>
    );
  }
  return (
    <Popover open={open} onOpenChange={openPicker}>
      <PopoverTrigger asChild>{trigger}</PopoverTrigger>
      <PopoverContent
        side="top"
        align="start"
        aria-label={t('askAi.targetTitle')}
        className="ask-target ask-target--popover"
        container={container}
        onCloseAutoFocus={(event) => {
          // The button, not whatever had the focus before: a press on it keeps the focus in the field.
          event.preventDefault();
          button.current?.focus();
        }}
      >
        <p className="ask-target__heading">{t('askAi.targetTitle')}</p>
        {body}
      </PopoverContent>
    </Popover>
  );
}
