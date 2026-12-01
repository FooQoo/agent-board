import type { Meta, StoryObj } from '@storybook/react-vite';
import { useTranslation } from 'react-i18next';
import { expect, fn, userEvent, within } from 'storybook/test';
import type { Message } from '@/shared/data/api/contracts';
import { modalDocsParameters } from '../../../../.storybook/support/modal-docs';
import {
  resolveSampleAttachment,
  SAMPLE_PROJECT,
  sampleMessages,
  sampleMessagesApi,
} from './messageSamples';
import { MessagesSurface } from './MessagesSurface';
import type { MessageDetail, MessagesApi } from './model/messages';

// The Story ID check reads the first `title:` of this file, so the meta comes first.
const meta = {
  title: 'Task/Messages/MessageNotice',
  component: Harness,
  args: { answer: fn(async () => undefined) },
  parameters: { layout: 'fullscreen', ...modalDocsParameters },
  globals: { locale: 'ja' },
} satisfies Meta<typeof Harness>;

export default meta;
type Story = StoryObj<typeof meta>;

const NOTICE_ID = 'Q-20';

const text = {
  ja: {
    title: '認証方式は、既存のメールログインに合わせました',
    body: '## 認証方式\n\nメールログインに合わせて実装を進めています。',
    ok: '了解',
    redo: 'やり直して',
    stop: '止めて',
  },
  en: {
    title: 'I matched the existing email login for the sign-in method',
    body: '## Sign-in method\n\nI am going on with the existing email login.',
    ok: 'Got it',
    redo: 'Redo',
    stop: 'Stop',
  },
} as const;

/** The notice of the stories: a question the agent asked without waiting, linked to one card. */
function notice(language: string): Message {
  const s = language.startsWith('ja') ? text.ja : text.en;
  return {
    id: NOTICE_ID,
    type: 'question',
    from: 'ai',
    to: 'human',
    turn: 'human',
    title: s.title,
    createdAt: '2026-11-17T09:00:00.000Z',
    tasks: [14],
    epicId: null,
    notice: true,
  };
}

function noticeApi(language: string, over: Partial<MessagesApi> = {}): MessagesApi {
  const s = language.startsWith('ja') ? text.ja : text.en;
  const base = sampleMessagesApi(language);
  return {
    ...base,
    read: async (projectId, id): Promise<MessageDetail> =>
      id === NOTICE_ID
        ? {
            id,
            type: 'question',
            body: s.body,
            choices: [
              { id: 'ok', label: s.ok },
              { id: 'redo', label: s.redo },
              { id: 'stop', label: s.stop },
            ],
            recommendedChoiceId: 'ok',
            notice: true,
            status: 'open',
            referencedBy: [14],
          }
        : base.read(projectId, id),
    ...over,
  };
}

interface HarnessProps {
  /** Where the list opens: a message to open at once, or the list of the AI's questions. */
  openId?: string;
  answer: MessagesApi['answer'];
}

function Harness({ openId, answer }: HarnessProps) {
  const { i18n } = useTranslation();
  const messages = [...sampleMessages(i18n.language), notice(i18n.language)];
  return (
    <MessagesSurface
      projectId={SAMPLE_PROJECT}
      messages={messages}
      kind="dialog"
      target={{ tab: 'fromAi', ...(openId ? { openId } : {}) }}
      api={noticeApi(i18n.language, { answer })}
      onChanged={() => {}}
      onClose={() => {}}
      resolveAttachment={resolveSampleAttachment}
    />
  );
}

const page = () => within(document.body);

/** The list marks the notice apart; only the two decisions count as unanswered. */
export const NoticeInList: Story = {
  play: async () => {
    const list = await page().findByRole('dialog', { name: 'メッセージ' });
    const panel = within(list).getByRole('tabpanel');
    await expect(within(panel).getAllByText('未回答')).toHaveLength(2);
    await expect(within(panel).getAllByText('通知').length).toBeGreaterThan(0);
    await expect(within(panel).getByText('答えなくても作業は進んでいます')).toBeInTheDocument();
    await expect(within(list).getByRole('tab', { name: /AI の質問/ })).toHaveTextContent('2');
  },
};

/** An opened notice says work goes on, holds no card back, and is closed by one press of Send. */
export const NoticeOpen: Story = {
  args: { openId: NOTICE_ID },
  play: async ({ args }) => {
    const dialog = await page().findByRole('dialog', { name: 'メッセージ' });
    await within(dialog).findByText('答えなくても作業は進んでいます');
    await expect(within(dialog).queryByText(/返事があるまで/)).toBeNull();
    const send = within(dialog).getByRole('button', { name: '回答を送る' });
    await expect(send).toBeEnabled();
    await userEvent.click(send);
    await expect(args.answer).toHaveBeenCalledTimes(1);
  },
};

/** English and dark: the same notice with its three choices. */
export const NoticeOpenEnDark: Story = {
  args: { openId: NOTICE_ID },
  globals: { locale: 'en', mode: 'dark' },
  play: async () => {
    const dialog = await page().findByRole('dialog', { name: 'Messages' });
    await within(dialog).findByText('Work continues without an answer');
    await expect(within(dialog).getByText('Redo')).toBeInTheDocument();
    await expect(within(dialog).getByText('Stop')).toBeInTheDocument();
  },
};
