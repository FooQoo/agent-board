import { ImageOffIcon, Maximize2Icon } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ImageLightbox } from '../../../shared/ui/lightbox/ImageLightbox';
import type { Attachment, ProjectId } from '../../../shared/api/contracts';
import { RowButton } from '@/shared/ui/row-button';

/** A card's complete image list, including images not referenced in its description. */
export function DetailAttachments({
  projectId,
  taskId,
  attachments,
  attachmentUrl,
}: {
  projectId: ProjectId;
  taskId: number;
  attachments: readonly Attachment[];
  attachmentUrl?: (id: string) => string;
}) {
  const { t } = useTranslation();
  const [zoom, setZoom] = useState<number | null>(null);
  const imageUrl =
    attachmentUrl ??
    ((id: string) => `/api/projects/${projectId}/tasks/${taskId}/attachments/${id}`);
  if (attachments.length === 0) return null;
  return (
    <section className="detail-attachments" aria-label={t('editor.attachmentsLabel')}>
      <h3 className="detail-attachments__heading">
        {t('editor.attachments')} · {attachments.length}
      </h3>
      <div className="detail-attachments__list">
        {attachments.map((attachment, index) => (
          <div key={attachment.id} className="detail-attachments__tile">
            <RowButton
              type="button"
              className="detail-attachments__preview"
              aria-label={t('editor.previewAttachment', { name: attachment.name })}
              onClick={() => setZoom(index)}
            >
              <AttachmentImage key={imageUrl(attachment.id)} url={imageUrl(attachment.id)} />
              <Maximize2Icon aria-hidden="true" />
            </RowButton>
            <span className="detail-attachments__name" title={attachment.name}>
              {attachment.name}
            </span>
          </div>
        ))}
      </div>
      {zoom !== null && (
        <ImageLightbox
          images={attachments.map((item) => ({ src: imageUrl(item.id), alt: item.name }))}
          startIndex={zoom}
          label={(index) => attachments[index]?.name ?? ''}
          onClose={() => setZoom(null)}
        />
      )}
    </section>
  );
}

function AttachmentImage({ url }: { url: string }) {
  const { t } = useTranslation();
  const [failed, setFailed] = useState(false);
  return failed ? (
    <span className="detail-attachments__missing">
      <ImageOffIcon aria-hidden="true" />
      {t('markdown.noImage')}
    </span>
  ) : (
    <img src={url} alt="" loading="lazy" onError={() => setFailed(true)} />
  );
}
