import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';
import { i18n } from '../../src/shared/i18n';
import '../../src/shared/i18n/docs-strings';
import { DocsDialogView } from '../../src/features/docs/ui/shell/DocsDialogView';
import { ConnectionSettingsView } from '../../src/features/monitor-connections/ui/ConnectionSettingsView';
import { DEFAULT_NOTIFICATION_SETTINGS } from '../../src/features/notification-settings/model';
import { NotificationDialogView } from '../../src/features/notification-settings/ui/NotificationDialogView';
import { OnboardingWelcome } from '../../src/features/onboarding/ui/OnboardingWelcome';
import { PushPromptDialogView } from '../../src/features/push-notifications/ui/PushPromptDialogView';
import { SummaryList } from '../../src/features/messages/center/SummaryList';
import { Header } from '../../src/shared/ui/app-header/Header';
import {
  FEATURE_STAGES_URL,
  PREVIEW_FEATURES,
  featureStagesUrl,
  type PreviewFeature,
} from '../../src/shared/ui/preview-feature/feature-stage';

const EN = 'https://fooqoo.github.io/agent-board/guide/feature-stages';
const JA = 'https://fooqoo.github.io/agent-board/ja/guide/feature-stages';
const READY_NOTIFICATIONS = {
  status: 'ready',
  settings: DEFAULT_NOTIFICATION_SETTINGS,
  saveFailed: false,
} as const;

beforeAll(() => {
  // jsdom has no matchMedia; the Docs dialog asks for the phone layout through it.
  window.matchMedia = ((query: string) => ({
    matches: false,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  })) as unknown as typeof window.matchMedia;
});

afterEach(async () => {
  cleanup();
  await i18n.changeLanguage('en');
});

describe('the list of preview features', () => {
  it('names exactly the approved features, each with its own anchor', () => {
    expect(Object.keys(PREVIEW_FEATURES).sort()).toEqual(['notifications', 'summary']);
    expect(Object.values(PREVIEW_FEATURES).map((f) => f.anchor)).toEqual([
      'notifications',
      'summary',
    ]);
  });

  it('builds the documentation link from the language and the anchor', () => {
    expect(FEATURE_STAGES_URL).toEqual({ en: EN, ja: JA });
    expect(featureStagesUrl('notifications', 'en')).toBe(`${EN}#notifications`);
    expect(featureStagesUrl('notifications', 'ja')).toBe(`${JA}#notifications`);
    expect(featureStagesUrl('summary', 'en')).toBe(`${EN}#summary`);
    expect(featureStagesUrl('summary', 'ja')).toBe(`${JA}#summary`);
  });
});

const entries = {
  notifications: () => <PushPromptDialogView onEnable={() => {}} onClose={() => {}} />,
  summary: () => (
    <SummaryList
      variant="dialog"
      controller={{
        projectId: 'p1',
        summaries: [],
        loading: false,
        dismissFailed: false,
        dismiss: () => {},
      }}
    />
  ),
} satisfies Record<PreviewFeature, () => React.ReactElement>;

const WORDS = {
  en: { badge: 'Public preview', link: 'documentation', base: EN },
  ja: { badge: 'パブリックプレビュー', link: 'ドキュメント', base: JA },
} as const;

describe.each(['en', 'ja'] as const)('the preview entries in %s', (locale) => {
  const words = WORDS[locale];

  it.each(Object.keys(entries) as (keyof typeof entries)[])('%s shows the badge', async (name) => {
    await i18n.changeLanguage(locale);
    render(entries[name]());
    const badge = screen.getByText(words.badge);
    expect(badge.getAttribute('data-slot')).toBe('badge');
    expect(badge.getAttribute('data-variant')).toBe('outline');
    expect(badge.getAttribute('data-preview-feature')).toBe(name);
  });

  it.each(Object.keys(entries) as (keyof typeof entries)[])(
    '%s shows the notice with its link',
    async (name) => {
      await i18n.changeLanguage(locale);
      render(entries[name]());
      const link = screen.getByRole('link', { name: words.link });
      expect(link.getAttribute('href')).toBe(`${words.base}#${PREVIEW_FEATURES[name].anchor}`);
      expect(link.getAttribute('target')).toBe('_blank');
      expect(link.getAttribute('rel')).toBe('noopener noreferrer');
      const sentence = link.closest('p')?.textContent ?? '';
      expect(sentence).toContain(
        locale === 'en'
          ? 'This feature is in public preview.'
          : 'この機能はパブリックプレビューです。',
      );
    },
  );

  it('shows the badge and notice in the Notifications dialog and keeps its name', async () => {
    await i18n.changeLanguage(locale);
    render(
      <NotificationDialogView
        kind="dialog"
        onClose={() => {}}
        state={READY_NOTIFICATIONS}
        onChange={() => {}}
      />,
    );
    const dialog = screen.getByRole('dialog', {
      name: locale === 'en' ? 'Notifications' : '通知',
    });
    const badge = within(dialog).getByText(words.badge);
    expect(badge.getAttribute('data-slot')).toBe('badge');
    expect(badge.getAttribute('data-variant')).toBe('outline');
    const link = within(dialog).getByRole('link', { name: words.link });
    expect(link.getAttribute('href')).toBe(`${words.base}#notifications`);
  });

  it('keeps the notification prompt dialog named after the feature, not the badge', async () => {
    await i18n.changeLanguage(locale);
    render(entries.notifications());
    expect(
      screen.getByRole('dialog', {
        name: locale === 'en' ? 'Turn on notifications?' : '通知をオンにしますか？',
      }),
    ).toBeTruthy();
  });
});

describe('a generally available screen', () => {
  it.each([
    { locale: 'en' as const, compact: false },
    { locale: 'en' as const, compact: true },
    { locale: 'ja' as const, compact: false },
    { locale: 'ja' as const, compact: true },
  ])('the Docs dialog shows none in $locale (compact=$compact)', async ({ locale, compact }) => {
    await i18n.changeLanguage(locale);
    render(
      <DocsDialogView
        status="ready"
        tree={[]}
        selectedPath={null}
        onSelectFile={() => {}}
        listWidth={280}
        onResize={() => {}}
        onClose={() => {}}
        compact={compact}
      />,
    );
    const dialog = screen.getByRole('dialog');
    expect(dialog.querySelector('[data-preview-feature]')).toBeNull();
    expect(within(dialog).queryByText(WORDS[locale].badge)).toBeNull();
    expect(within(dialog).queryByRole('link', { name: WORDS[locale].link })).toBeNull();
  });

  it.each(['en', 'ja'] as const)(
    'the remote connection dialog shows none in %s',
    async (locale) => {
      await i18n.changeLanguage(locale);
      render(
        <ConnectionSettingsView
          open
          onOpenChange={() => {}}
          status="needs_config"
          draft={{ provider: 'ngrok', token: '', save: false, domain: '' }}
          onConnect={() => {}}
          onStop={() => {}}
          onResetToken={() => {}}
        />,
      );
      const dialog = screen.getByRole('dialog');
      expect(dialog.querySelector('[data-preview-feature]')).toBeNull();
      expect(within(dialog).queryByText(WORDS[locale].badge)).toBeNull();
      expect(within(dialog).queryByRole('link', { name: WORDS[locale].link })).toBeNull();
    },
  );

  it('shows no preview badge or notice', () => {
    const { container } = render(<Header />);
    expect(container.querySelector('[data-preview-feature]')).toBeNull();
    expect(screen.queryByText('Public preview')).toBeNull();
    expect(screen.queryByText(/public preview/i)).toBeNull();
  });

  it.each(['en', 'ja'] as const)('the first-run welcome shows none in %s', async (locale) => {
    await i18n.changeLanguage(locale);
    render(<OnboardingWelcome onStart={() => {}} onSkip={() => {}} />);
    const dialog = screen.getByRole('dialog');
    expect(within(dialog).queryByText(WORDS[locale].badge)).toBeNull();
    expect(within(dialog).queryByRole('link')).toBeNull();
  });
});
