import '../../../shared/i18n/onboarding-strings';
import type { ReactNode } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, within } from 'storybook/test';
import { useTranslation } from 'react-i18next';
import type { SpotlightRect } from '../../../shared/ui/spotlight/Spotlight';
import { OnboardingComplete } from './OnboardingComplete';
import { OnboardingGuidePanel } from './OnboardingGuidePanel';
import { OnboardingStage } from './OnboardingStage';
import { OnboardingWelcome } from './OnboardingWelcome';
import { Surface } from '../../../shared/ui/surface/Surface';
import './onboarding.css';

/*
 * The guide parts with neutral stand-ins for the board. The full screens of the approved mock, which
 * use the product's header, task card and answer form, are composed in app/onboarding.
 */

type ScreenKind =
  | 'welcome'
  | 'samples'
  | 'running'
  | 'pending'
  | 'resumed'
  | 'complete'
  | 'compact'
  | 'overDialog';

const TARGET_SAMPLES: SpotlightRect = { x: 30, y: 126, width: 390, height: 220 };
const TARGET_RUNNING: SpotlightRect = { x: 442, y: 126, width: 396, height: 118 };
const TARGET_PENDING: SpotlightRect = { x: 442, y: 126, width: 396, height: 496 };

/** A stand-in card with the mock's size and spacing, so the guide's spotlight has something to frame. */
function StandInCard({ title }: { title: string }) {
  return (
    <div
      style={{
        boxSizing: 'border-box',
        height: 90,
        padding: '14px 16px',
        borderRadius: 8,
        background: 'var(--r-surface)',
        color: 'var(--r-text)',
        fontSize: 14,
      }}
    >
      {title}
    </div>
  );
}

function StandInStage({
  target,
  cards,
  guide,
  overDialog = false,
}: {
  target: SpotlightRect | null;
  cards: ReactNode[];
  guide: ReactNode;
  overDialog?: boolean;
}) {
  return (
    <OnboardingStage
      target={target}
      overDialog={overDialog}
      onExit={fn()}
      renderTarget={
        <div
          style={{
            position: 'absolute',
            inset: 0,
            padding: '9px 10px',
            display: 'flex',
            flexDirection: 'column',
            gap: 12,
          }}
        >
          {cards}
        </div>
      }
      guide={guide}
    />
  );
}

function GuideScreen({ kind }: { kind: ScreenKind }) {
  const { t } = useTranslation();
  const total = 4;
  const panel = (
    index: number,
    key: 'samples' | 'running' | 'pending' | 'resumed',
    extra: Partial<Parameters<typeof OnboardingGuidePanel>[0]> = {},
  ) => (
    <OnboardingGuidePanel
      index={index}
      total={total}
      title={t(`onboarding.steps.${key}.title`)}
      body={t(`onboarding.steps.${key}.body`)}
      hint={t('onboarding.guide.readFirst')}
      actionLabel={t('onboarding.guide.next')}
      onAction={fn()}
      onExit={fn()}
      {...extra}
    />
  );
  switch (kind) {
    case 'welcome':
      return <OnboardingWelcome onStart={fn()} onSkip={fn()} />;
    case 'samples':
      return (
        <StandInStage
          target={TARGET_SAMPLES}
          cards={[<StandInCard key="a" title="1" />, <StandInCard key="b" title="2" />]}
          guide={panel(1, 'samples', { actionLabel: t('onboarding.guide.watch') })}
        />
      );
    case 'running':
      return (
        <StandInStage
          target={TARGET_RUNNING}
          cards={[<StandInCard key="a" title="1" />]}
          guide={panel(2, 'running')}
        />
      );
    case 'pending':
      return (
        <StandInStage
          target={TARGET_PENDING}
          cards={[<StandInCard key="p" title="2" />]}
          guide={panel(3, 'pending', {
            waitingBadge: t('onboarding.guide.waitingBadge'),
            hint: t('onboarding.guide.waitingHint'),
          })}
        />
      );
    case 'resumed':
      return (
        <StandInStage
          target={{ x: 442, y: 126, width: 396, height: 118 }}
          cards={[<StandInCard key="r" title="2" />]}
          guide={panel(4, 'resumed')}
        />
      );
    case 'complete':
      return <OnboardingComplete onFinish={fn()} />;
    case 'compact':
      return (
        <StandInStage
          target={null}
          cards={[]}
          guide={panel(3, 'pending', {
            compact: true,
            waitingBadge: t('onboarding.guide.waitingBadge'),
            hint: t('onboarding.guide.waitingHint'),
          })}
        />
      );
    case 'overDialog':
      return (
        <>
          <StandInStage
            target={null}
            cards={[]}
            overDialog
            guide={panel(1, 'samples', { actionLabel: t('onboarding.guide.watch') })}
          />
          <Surface
            kind="dialog"
            exclusive={false}
            title="Ask AI"
            closeLabel="Close"
            onClose={fn()}
            footer={<button type="button">Send</button>}
          >
            <div style={{ height: 900 }}>Request</div>
          </Surface>
        </>
      );
  }
}

const meta = {
  title: 'Features/Onboarding/Guide',
  component: GuideScreen,
  parameters: { layout: 'fullscreen' },
  args: { kind: 'welcome' },
} satisfies Meta<typeof GuideScreen>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Welcome: Story = {
  args: { kind: 'welcome' },
  play: async () => {
    await expect(within(document.body).getByRole('dialog')).toBeInTheDocument();
  },
};
/** The first-run welcome is generally available: no public preview badge, notice, or link. */
export const WelcomeWithoutPreviewBadge: Story = {
  args: { kind: 'welcome' },
  play: async () => {
    const dialog = within(document.body).getByRole('dialog');
    await expect(dialog).toHaveAccessibleName('Try Agent Board');
    await expect(within(dialog).queryByText('Public preview')).toBeNull();
    await expect(within(dialog).queryByRole('link')).toBeNull();
  },
};

/** The same screen in Japanese, in the dark theme, on a phone-width window. */
export const WelcomeJapaneseDarkNarrow: Story = {
  args: { kind: 'welcome' },
  globals: { locale: 'ja', mode: 'dark', width: 'phone-375' },
  play: async () => {
    const dialog = within(document.body).getByRole('dialog');
    await expect(within(dialog).queryByText('パブリックプレビュー')).toBeNull();
  },
};

export const SamplesCreated: Story = { args: { kind: 'samples' } };
export const AutomaticProgress: Story = { args: { kind: 'running' } };
export const DecisionNeeded: Story = { args: { kind: 'pending' } };
export const ResumedAfterAnswer: Story = { args: { kind: 'resumed' } };
export const Completed: Story = { args: { kind: 'complete' } };

/** On the phone the explanation shrinks to a strip at the top while the answer sheet is open. */
export const AnswerSheetStripNarrow: Story = {
  args: { kind: 'compact' },
  globals: { locale: 'ja', width: 'phone-375' },
  play: async () => {
    await expect(document.querySelector('.onboarding-panel--compact')).not.toBeNull();
    await expect(document.querySelector('.onboarding-panel__title')).toBeNull();
  },
};

/** Two buttons in a row split the row evenly, on the welcome of a phone-width window. */
export const WelcomeButtonsEvenNarrow: Story = {
  args: { kind: 'welcome' },
  globals: { locale: 'ja', width: 'phone-375' },
  play: async () => {
    const dialog = within(document.body).getByRole('dialog');
    const widths = within(dialog)
      .getAllByRole('button')
      .map((button) => button.getBoundingClientRect().width);
    await expect(widths).toHaveLength(2);
    await expect(Math.abs((widths[0] ?? 0) - (widths[1] ?? 0))).toBeLessThan(2);
  },
};

/**
 * On the PC the request box and the answer form are dialogs opened over the stage. The panel stays
 * in front of them and can be clicked, and the dialog sits above the panel instead of under it.
 */
export const PanelOverDialog: Story = {
  args: { kind: 'overDialog' },
  play: async () => {
    const panel = document.querySelector<HTMLElement>('.onboarding-panel');
    const dialog = document.querySelector<HTMLElement>(
      '[data-slot="dialog-content"].surface-modal',
    );
    await expect(panel).not.toBeNull();
    await expect(dialog).not.toBeNull();
    const action = panel?.querySelector<HTMLElement>('.onboarding-panel__foot button');
    const box = action?.getBoundingClientRect();
    const hit = box
      ? document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2)
      : null;
    await expect(hit !== null && action?.contains(hit)).toBe(true);
    // The layout below only holds where the PC board is shown; the test browser may be narrower.
    if (window.innerWidth < 768) return;
    // The stage and the dialog open together here, so the stage hides the dialog from the
    // accessibility tree; the button is found by its place instead of its role.
    const send = dialog?.querySelector<HTMLElement>('.surface__footer button');
    await expect(send).not.toBeNull();
    const sendBox = (send as HTMLElement).getBoundingClientRect();
    const sendHit = document.elementFromPoint(
      sendBox.left + sendBox.width / 2,
      sendBox.top + sendBox.height / 2,
    );
    await expect(sendHit !== null && send?.contains(sendHit)).toBe(true);
    const panelTop = panel?.getBoundingClientRect().top ?? 0;
    await expect(dialog?.getBoundingClientRect().bottom ?? 0).toBeLessThanOrEqual(panelTop);
  },
};
