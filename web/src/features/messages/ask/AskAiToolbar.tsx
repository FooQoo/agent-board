import { ImageIcon, SendIcon } from 'lucide-react';
import { type ReactNode, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { ComposerThumbs } from '@/shared/ui/editor/ComposerThumbs';
import { keepFocusOnPress } from '@/shared/ui/keepFocus';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';
import type { EditorAttachment } from '../../../shared/ui/editor/attachmentTypes';

/** The footer of the Ask AI composer: the error line, the card and its preview line, the attached
 * thumbnails (or, on a phone with the keyboard up, one line in their place), and the toolbar. The
 * toolbar holds "Image", "Card" and the agent from the left, and the send button at the right; in a
 * narrow form the controls it shows share the width left of the send button equally (ask-ai.css). */
export function AskAiToolbar({
  images,
  error,
  saving,
  canSend,
  canAddImages,
  onFiles,
  onRemove,
  onSend,
  pick,
  agent,
  preview,
  sendLabel,
  folded,
}: {
  images: readonly EditorAttachment[];
  error: string;
  saving: boolean;
  canSend: boolean;
  canAddImages: boolean;
  onFiles: (files: File[]) => void;
  onRemove: (id: string) => void;
  onSend: () => void;
  /** The "Card" button, drawn right of the image button. */
  pick?: ReactNode;
  /** The agent that plans a request with no card, drawn right of the "Card" button. */
  agent?: ReactNode;
  /** The chosen card and the one line that says what a send will do, drawn above the toolbar. */
  preview?: ReactNode;
  /** The send button's label when it is not "Send request". */
  sendLabel?: string;
  /**
   * The one line that stands in for the preview and the thumbnails while the phone's keyboard is up
   * (ask-ai.css shows one or the other). Both stay mounted, so nothing chosen or attached is lost.
   */
  folded?: ReactNode;
}) {
  const { t } = useTranslation();
  const picker = useRef<HTMLInputElement>(null);
  return (
    <>
      {error && (
        <p className="ask-ai__error" role="alert">
          {error}
        </p>
      )}
      {folded}
      <div className="ask-ai__unfolded">
        {preview}
        {images.length > 0 && (
          <ComposerThumbs
            attachments={images}
            label={t('editor.attachmentsLabel')}
            removeLabel={(name) => t('askAi.removeImage', { name })}
            disabled={saving}
            onRemove={onRemove}
          />
        )}
      </div>
      <div className="ask-ai__toolbar">
        <div className="ask-ai__tools">
          {canAddImages && (
            <>
              <input
                ref={picker}
                className="ask-ai__picker"
                type="file"
                accept="image/png,image/jpeg,image/webp,image/gif"
                multiple
                tabIndex={-1}
                aria-hidden="true"
                onChange={(event) => {
                  onFiles(Array.from(event.currentTarget.files ?? []));
                  event.currentTarget.value = '';
                }}
              />
              <Button
                type="button"
                variant="ghost"
                disabled={saving}
                onClick={() => picker.current?.click()}
              >
                <ImageIcon aria-hidden="true" />
                {t('askAi.image')}
              </Button>
            </>
          )}
          {pick}
          {agent}
        </div>
        <Button
          type="button"
          className="ask-ai__send"
          busy={saving}
          disabled={!canSend}
          onClick={onSend}
          {...keepFocusOnPress}
        >
          {saving ? <SpinnerIcon size="inherit" /> : <SendIcon aria-hidden="true" />}
          {sendLabel ?? t('askAi.submit')}
        </Button>
      </div>
    </>
  );
}
