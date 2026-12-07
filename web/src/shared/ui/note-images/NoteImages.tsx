import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { cn } from '@/shared/lib/classnames/utils';
import { ImageLightbox } from '@/shared/ui/lightbox/ImageLightbox';
import { RowButton } from '@/shared/ui/row-button';

/** A picture sent with a note: its stored name and where it is served. */
export interface NoteImage {
  name: string;
  url: string;
}

/**
 * The pictures sent with a note: small thumbnails under its text that open in the shared viewer.
 * `align` puts them at the end of the line, under a note on the right, or at its start.
 */
export function NoteImages({
  images,
  align = 'end',
  label,
}: {
  images: readonly NoteImage[];
  align?: 'start' | 'end';
  /** The name of the list; the note's pictures by default. */
  label?: string;
}) {
  const { t } = useTranslation();
  const [zoom, setZoom] = useState<number | null>(null);
  const trigger = useRef<HTMLElement | null>(null);
  if (images.length === 0) return null;
  return (
    <>
      <ul
        className={cn(
          'm-0 flex list-none flex-wrap gap-1.5 p-0',
          align === 'end' ? 'justify-end' : 'justify-start',
        )}
        aria-label={label ?? t('runLog.noteImages')}
      >
        {images.map((image, index) => (
          <li key={image.name}>
            <RowButton
              type="button"
              className="block size-16 overflow-hidden rounded-lg border border-border bg-card p-0"
              aria-label={t('editor.previewAttachment', { name: image.name })}
              onClick={(event) => {
                trigger.current = event.currentTarget;
                setZoom(index);
              }}
            >
              <img src={image.url} alt="" className="size-full object-cover" loading="lazy" />
            </RowButton>
          </li>
        ))}
      </ul>
      {zoom !== null && (
        <ImageLightbox
          images={images.map((image) => ({ src: image.url, alt: image.name }))}
          startIndex={zoom}
          label={(index) => images[index]?.name ?? ''}
          onClose={() => setZoom(null)}
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            trigger.current?.focus();
          }}
        />
      )}
    </>
  );
}
