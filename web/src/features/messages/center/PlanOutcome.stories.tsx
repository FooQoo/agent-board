import type { Meta, StoryObj } from '@storybook/react-vite';
import { useEffect, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
import type { Message, MessagePlan } from '@/shared/data/api/contracts';
import { modalDocsParameters } from '../../../../.storybook/support/modal-docs';
import { StoryRunLogHost } from '../../../../.storybook/support/runSlots';
import { MessageCenter } from './MessageCenter';
import { SAMPLE_PROJECT, sampleMessagesApi } from './messageSamples';
import type { MessageDetail, MessagesApi } from './model/messages';
import { useMessagesPanel } from './useMessagesPanel';

/** The five requests that name no card, one in each state the planning can be in. */
const REQUESTS: { id: string; en: string; ja: string; plan: MessagePlan; reason?: string }[] = [
  {
    id: 'Q-31',
    en: 'Add a way back to the login screen for people who forgot their password.',
    ja: 'ログイン画面に、パスワードを忘れたときの導線を足して。',
    plan: { state: 'planning', endedAt: null, cards: [], epicId: null, failure: null },
  },
  {
    id: 'Q-32',
    en: 'Make the project switcher list searchable.',
    ja: 'プロジェクト切り替えの一覧を検索できるようにして。',
    plan: {
      state: 'done',
      endedAt: '2026-11-30T09:10:00.000Z',
      cards: [901],
      epicId: null,
      failure: null,
    },
  },
  {
    id: 'Q-33',
    en: 'Rebuild the login with outside accounts.',
    ja: '外部アカウントでのログインを含めて、ログインを作り直して。',
    plan: {
      state: 'done',
      endedAt: '2026-11-30T09:20:00.000Z',
      cards: [902, 903, 904],
      epicId: 'LOGIN-2',
      failure: null,
    },
  },
  {
    id: 'Q-34',
    en: 'Move the settings dialog to its own page.',
    ja: '設定ダイアログを専用のページに移して。',
    plan: {
      state: 'failed',
      endedAt: '2026-11-30T09:30:00.000Z',
      cards: [],
      epicId: null,
      failure: 'error',
    },
    reason: 'rate_limited',
  },
  {
    id: 'Q-35',
    en: 'Let people pick which sign-in methods to offer.',
    ja: 'ログイン方法を選べるようにして。',
    plan: {
      state: 'awaiting',
      endedAt: '2026-11-30T09:40:00.000Z',
      cards: [],
      epicId: null,
      failure: null,
    },
  },
];

/** The question the awaiting plan asked for Q-35. */
const PLAN_QUESTION_ID = 'Q-12';

function messagesOf(language: string): Message[] {
  const lang = language.startsWith('ja') ? 'ja' : 'en';
  const requests = REQUESTS.map(
    (request): Message => ({
      id: request.id,
      type: 'request',
      from: 'human',
      to: 'ai',
      turn: request.plan.state === 'planning' ? 'ai' : 'human',
      title: request[lang],
      createdAt: `2026-11-30T09:0${REQUESTS.indexOf(request)}:00.000Z`,
      tasks: [],
      epicId: null,
      plan: request.plan,
    }),
  );
  const question: Message = {
    id: PLAN_QUESTION_ID,
    type: 'question',
    from: 'ai',
    to: 'human',
    turn: 'human',
    title:
      lang === 'ja' ? 'ログイン方法は何を出しますか?' : 'Which sign-in methods should it offer?',
    createdAt: '2026-11-30T09:41:00.000Z',
    tasks: [],
    epicId: null,
    requestId: 'Q-35',
  };
  return [...requests, question];
}

interface HarnessProps {
  variant: 'board' | 'phone';
  openId?: string;
  tab?: 'fromYou';
  resend: NonNullable<MessagesApi['resend']>;
}

/** The band and the list over the four requests; opening one reads its plan. */
function Harness({ variant, openId, tab = 'fromYou', resend }: HarnessProps) {
  const { i18n } = useTranslation();
  const panel = useMessagesPanel();
  const messages = useMemo(() => messagesOf(i18n.language), [i18n.language]);
  const api = useMemo(() => {
    const sampleApi = sampleMessagesApi(i18n.language);
    return sampleMessagesApi(i18n.language, {
      resend,
      read: async (projectId, id): Promise<MessageDetail> => {
        if (id === PLAN_QUESTION_ID) return sampleApi.read(projectId, id);
        const request = REQUESTS.find((item) => item.id === id);
        if (!request) throw new Error(`No sample request ${id}.`);
        return {
          id,
          type: 'request',
          body: request[i18n.language.startsWith('ja') ? 'ja' : 'en'],
          choices: [],
          recommendedChoiceId: null,
          status: 'accepted',
          referencedBy: [],
          // Every sample plan has run, so its log can be opened and the reason it stopped shows.
          planning: {
            ...request.plan,
            hasRun: true,
            reason: request.reason ?? null,
            ...(request.plan.state === 'awaiting' && {
              questions: [{ id: PLAN_QUESTION_ID, status: 'open' as const }],
            }),
          },
        };
      },
    });
  }, [i18n.language, resend]);
  const { open } = panel;
  // biome-ignore lint/correctness/useExhaustiveDependencies: the list opens once, as a Story starts.
  useEffect(() => {
    open({ tab, ...(openId ? { openId } : {}) });
  }, []);
  // The screens host the run log; a request's log opens there.
  return (
    <StoryRunLogHost kind="dialog" projectId={SAMPLE_PROJECT}>
      <div style={{ padding: variant === 'board' ? 24 : 8 }}>
        <MessageCenter
          projectId={SAMPLE_PROJECT}
          messages={messages}
          variant={variant}
          panel={panel}
          api={api}
          onChanged={() => {}}
        />
      </div>
    </StoryRunLogHost>
  );
}

const meta = {
  title: 'Task/Messages/PlanOutcome',
  component: Harness,
  args: { variant: 'board', resend: fn(async () => undefined) },
  parameters: { layout: 'fullscreen', ...modalDocsParameters },
  globals: { locale: 'ja' },
} satisfies Meta<typeof Harness>;

export default meta;
type Story = StoryObj<typeof meta>;

const page = () => within(document.body);
const phone = { storyFrame: 'monitor', layout: 'fullscreen', ...modalDocsParameters } as const;

/** A request that was picked up stays in "Your requests" with the state of its planning. */
export const ListShowsPlanning: Story = {
  play: async () => {
    const dialog = await page().findByRole('dialog', { name: 'メッセージ' });
    await expect(within(dialog).getByText('計画中')).toBeInTheDocument();
    await expect(within(dialog).getAllByText('計画済み')).toHaveLength(2);
    await expect(within(dialog).getByText('計画できず')).toBeInTheDocument();
    await expect(within(dialog).getAllByRole('listitem').length).toBeGreaterThanOrEqual(4);
  },
};

/** The list in English and dark. */
export const ListEnDark: Story = {
  globals: { locale: 'en', mode: 'dark' },
  play: async () => {
    const dialog = await page().findByRole('dialog', { name: 'Messages' });
    await expect(within(dialog).getByText('Planning')).toBeInTheDocument();
    await expect(within(dialog).getByText('Not planned')).toBeInTheDocument();
  },
};

/** The phone's list. */
export const PhoneList: Story = {
  args: { variant: 'phone' },
  parameters: phone,
  globals: { locale: 'ja', width: 'phone-375' },
  play: async () => {
    const sheet = await page().findByRole('dialog', { name: 'メッセージ' });
    await expect(within(sheet).getByText('計画中')).toBeInTheDocument();
  },
};

/** While the planning session works the request says so, and offers no withdrawal. */
export const Planning: Story = {
  args: { openId: 'Q-31' },
  play: async () => {
    const dialog = await page().findByRole('dialog', { name: 'メッセージ' });
    const outcome = await within(dialog).findByRole('region', { name: 'この依頼の計画' });
    await expect(within(outcome).getByText(/計画しています/)).toBeInTheDocument();
    await expect(within(dialog).queryByRole('button', { name: '取り下げる' })).toBeNull();
  },
};

/** The phone, in English and dark, while planning. */
export const PhonePlanningEnDark: Story = {
  args: { variant: 'phone', openId: 'Q-31' },
  parameters: phone,
  globals: { locale: 'en', mode: 'dark', width: 'phone-375' },
  play: async () => {
    const sheet = await page().findByRole('dialog', { name: 'Messages' });
    await expect(
      await within(sheet).findByText(/A planning session is working on this request/),
    ).toBeInTheDocument();
  },
};

/** The plan made one card; it opens from the request. */
export const DoneOneCard: Story = {
  args: { openId: 'Q-32' },
  play: async () => {
    const dialog = await page().findByRole('dialog', { name: 'メッセージ' });
    await expect(
      await within(dialog).findByText('計画で1枚のカードができました。'),
    ).toBeInTheDocument();
    await expect(
      within(dialog).getByRole('link', { name: 'カード #901 を開く' }),
    ).toBeInTheDocument();
  },
};

/** The plan made an epic and several cards, and says why they wait in Backlog. */
export const DoneEpicWithCards: Story = {
  args: { openId: 'Q-33' },
  globals: { locale: 'en' },
  play: async () => {
    const dialog = await page().findByRole('dialog', { name: 'Messages' });
    await expect(
      await within(dialog).findByText('The plan made epic LOGIN-2 with 3 cards.'),
    ).toBeInTheDocument();
    for (const id of [902, 903, 904])
      await expect(
        within(dialog).getByRole('link', { name: `Open card #${id}` }),
      ).toBeInTheDocument();
    await expect(within(dialog).getByText(/wait in Backlog/)).toBeInTheDocument();
  },
};

/** The phone, Japanese and dark: an epic with several cards. */
export const PhoneDoneEpicJaDark: Story = {
  args: { variant: 'phone', openId: 'Q-33' },
  parameters: phone,
  globals: { locale: 'ja', mode: 'dark', width: 'phone-375' },
  play: async () => {
    const sheet = await page().findByRole('dialog', { name: 'メッセージ' });
    await expect(
      await within(sheet).findByText('計画でエピックLOGIN-2と3枚のカードができました。'),
    ).toBeInTheDocument();
  },
};

/** A failed plan says why and lets the person send the request again. */
export const FailedSendAgain: Story = {
  args: { openId: 'Q-34' },
  globals: { locale: 'en' },
  play: async ({ args }) => {
    const dialog = await page().findByRole('dialog', { name: 'Messages' });
    await expect(
      await within(dialog).findByText('The planning session failed before it made any card.'),
    ).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Send again' }));
    await waitFor(() =>
      expect(args.resend).toHaveBeenCalledWith(
        SAMPLE_PROJECT,
        'Move the settings dialog to its own page.',
      ),
    );
  },
};

/** The phone, Japanese and dark: a failed plan. */
export const PhoneFailedJaDark: Story = {
  args: { variant: 'phone', openId: 'Q-34' },
  parameters: phone,
  globals: { locale: 'ja', mode: 'dark', width: 'phone-375' },
  play: async () => {
    const sheet = await page().findByRole('dialog', { name: 'メッセージ' });
    await expect(
      await within(sheet).findByRole('button', { name: '依頼し直す' }),
    ).toBeInTheDocument();
  },
};

/** A failed plan says why it stopped, and the log of its run opens from the request. */
export const FailedReasonAndLog: Story = {
  args: { openId: 'Q-34' },
  globals: { locale: 'en' },
  play: async () => {
    const dialog = await page().findByRole('dialog', { name: 'Messages' });
    await expect(
      await within(dialog).findByText('The planning agent reached its usage limit.'),
    ).toBeInTheDocument();
    await expect(
      within(dialog).getByRole('button', { name: "Open the agent's log" }),
    ).toBeEnabled();
  },
};

/** The same on a phone, in Japanese and dark: the reason, and the way to the log. */
export const PhoneFailedReasonJaDark: Story = {
  args: { variant: 'phone', openId: 'Q-34' },
  parameters: phone,
  globals: { locale: 'ja', mode: 'dark', width: 'phone-375' },
  play: async () => {
    const sheet = await page().findByRole('dialog', { name: 'メッセージ' });
    await expect(
      await within(sheet).findByText('計画のエージェントが使用量の上限に達しました。'),
    ).toBeInTheDocument();
    await expect(
      within(sheet).getByRole('button', { name: 'エージェントのログを開く' }),
    ).toBeInTheDocument();
  },
};

/** A plan that ended with a question left is awaiting the answer, not failed, and links to the question. */
export const AwaitingAnswer: Story = {
  args: { openId: 'Q-35' },
  globals: { locale: 'en' },
  play: async () => {
    const dialog = await page().findByRole('dialog', { name: 'Messages' });
    const outcome = await within(dialog).findByRole('region', { name: 'Planning of this request' });
    await expect(within(outcome).getByText('Awaiting answer')).toBeInTheDocument();
    await expect(within(outcome).queryByRole('alert')).toBeNull();
    await expect(within(outcome).queryByText('Not planned')).toBeNull();
    await userEvent.click(within(outcome).getByRole('button', { name: 'Open question Q-12' }));
    await expect(
      await within(dialog).findByRole('heading', { name: 'What to do with existing user data' }),
    ).toBeInTheDocument();
    await expect(
      within(dialog).getByRole('radiogroup', { name: 'Your answer' }),
    ).toBeInTheDocument();
  },
};

/** The list marks the awaiting plan in Japanese. */
export const ListShowsAwaiting: Story = {
  play: async () => {
    const dialog = await page().findByRole('dialog', { name: 'メッセージ' });
    await expect(within(dialog).getByText('回答待ち')).toBeInTheDocument();
  },
};

/** The phone, Japanese and dark: an awaiting plan and its question. */
export const PhoneAwaitingJaDark: Story = {
  args: { variant: 'phone', openId: 'Q-35' },
  parameters: phone,
  globals: { locale: 'ja', mode: 'dark', width: 'phone-375' },
  play: async () => {
    const sheet = await page().findByRole('dialog', { name: 'メッセージ' });
    await expect(
      await within(sheet).findByRole('button', { name: '質問 Q-12 を開く' }),
    ).toBeInTheDocument();
  },
};

/** A plan that is still working offers its log too, to follow it and steer it. */
export const PlanningOpensTheLog: Story = {
  args: { openId: 'Q-31' },
  globals: { locale: 'en' },
  play: async () => {
    const dialog = await page().findByRole('dialog', { name: 'Messages' });
    await expect(
      await within(dialog).findByRole('button', { name: "Open the agent's log" }),
    ).toBeInTheDocument();
  },
};
