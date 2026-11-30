import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { DecisionQuestion } from '../answer/DecisionQuestion';
import { QuestionMarks } from './MessageDetailParts';
import type { MessageDetail } from './model/messages';

/** An answered question and its answer, read only, until an AI takes the answer in. */
export function AnsweredMessage({
  detail,
  back,
  resolveAttachment,
  resolveImage,
}: {
  detail: MessageDetail;
  back: ReactNode;
  resolveAttachment?: (id: string) => string | null;
  resolveImage?: (src: string) => string | null;
}) {
  const { t } = useTranslation();
  const reply = detail.reply;
  const answer = [reply?.choiceLabel, reply?.text].filter(Boolean).join(' — ');
  // The answer's images are stored with the question, so they are drawn like the images of its body.
  const answerImages = (reply?.images ?? [])
    .map((name) => `![${name}](attachments/${name})`)
    .join('\n\n');
  return (
    <div className="message-detail">
      {back}
      <QuestionMarks detail={detail} />
      <p className="message-detail__blocks">{t('messages.detail.answerNote')}</p>
      <DecisionQuestion
        question={detail.body}
        resolveAttachment={resolveAttachment}
        resolveImage={resolveImage}
      />
      {(answer !== '' || answerImages !== '') && (
        <section className="message-detail__answer" aria-label={t('messages.detail.yourAnswer')}>
          <h3>{t('messages.detail.yourAnswer')}</h3>
          {answer !== '' && <p>{answer}</p>}
          {answerImages !== '' && (
            <DecisionQuestion question={answerImages} resolveImage={resolveImage} />
          )}
        </section>
      )}
    </div>
  );
}
