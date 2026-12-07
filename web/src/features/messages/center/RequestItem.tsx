import { Trash2Icon } from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { Message } from '@/shared/data/api/contracts';
import { Button } from '@/shared/ui/button';
import { MessageRow } from './MessageRow';
import { SwipeTrash } from './SwipeTrash';

/**
 * One of your requests, which can be removed whatever its state. As a board card does, a hold
 * chooses the row (a focus ring shows) and a left swipe then shows the trash; a short tap opens the
 * request, and a sideways move on a row that is not chosen switches the tabs. A trash button
 * beside the row reaches the same removal from the keyboard: on a PC it shows while the pointer or
 * the focus is on the row, and on a phone only when it has the focus. The trash asks first, under
 * the row, what removing does in the request's state.
 */
export function RequestItem({
  message,
  variant,
  revealed,
  onReveal,
  armed,
  onArm,
  onOpen,
  onTrash,
  confirm,
}: {
  message: Message;
  variant: 'dialog' | 'sheet';
  revealed: boolean;
  onReveal: (open: boolean) => void;
  armed: boolean;
  onArm: () => void;
  onOpen: () => void;
  onTrash: () => void;
  confirm: ReactNode;
}) {
  const { t } = useTranslation();
  const label = t('messages.list.setAside', { id: message.id });
  return (
    <li className={variant === 'dialog' ? 'message-item message-item--pc' : 'message-item'}>
      <SwipeTrash
        revealed={revealed}
        onReveal={onReveal}
        onDismiss={onTrash}
        label={label}
        bodyClassName="message-item__body"
        hold={{ armed, onArm }}
        itemKey={messageKey(message.id)}
      >
        {({ consumesClick }) => (
          <MessageRow
            message={message}
            onOpen={() => {
              if (consumesClick()) return;
              if (revealed) onReveal(false);
              else onOpen();
            }}
          />
        )}
      </SwipeTrash>
      <Button
        type="button"
        variant="ghost"
        size="s"
        iconOnly
        className={
          variant === 'dialog'
            ? 'message-item__trash'
            : 'message-item__trash message-item__trash--keys'
        }
        aria-label={label}
        title={label}
        onClick={onTrash}
      >
        <Trash2Icon aria-hidden="true" />
      </Button>
      {confirm}
    </li>
  );
}

/** The name of a removable message row's element, so a press outside the chosen row can let it go. */
export const messageKey = (id: string) => `message-${id}`;
