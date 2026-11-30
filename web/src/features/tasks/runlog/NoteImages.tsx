import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ImageLightbox } from '@/shared/ui/lightbox/ImageLightbox';
import type { NoteImage } from './taskNotes';

/** The pictures sent with a note: small thumbnails under its text that open in the shared viewer. */
export function NoteImages({ images }: { images: readonly NoteImage[] }) {
  const { t } = useTranslation();
  const [zoom, setZoom] = useState<number | null>(null);
  const trigger = useRef<HTMLElement | null>(null);
  if (images.length === 0) return null;
  return (
    <>
      <ul
        className="m-0 flex list-none flex-wrap justify-end gap-1.5 p-0"
        aria-label={t('runLog.noteImages')}
      >
        {images.map((image, index) => (
          <li key={image.name}>
            <button
              type="button"
              className="block size-16 overflow-hidden rounded-lg border border-border bg-card p-0 outline-none focus-visible:ring-2 focus-visible:ring-ring/50"
              aria-label={t('editor.previewAttachment', { name: image.name })}
              onClick={(event) => {
                trigger.current = event.currentTarget;
                setZoom(index);
              }}
            >
              <img src={image.url} alt="" className="size-full object-cover" loading="lazy" />
            </button>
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
