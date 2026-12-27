import type { Meta, StoryObj } from '@storybook/react-vite';
import { type ReactNode, useLayoutEffect, useMemo, useState } from 'react';
import { expect, userEvent, waitFor, within } from 'storybook/test';
import { unconnectedMonitorReadResolvers } from './contracts';
import { withMonitorFixtureData } from './fixture-provider';
import { MonitorProject } from './MonitorProject';
import { createMonitorFixture, createMonitorFixtureProps } from './mock';
import { createMonitorFixtureAdapter } from './mock-adapter';
import { ProjectSwitcher } from '@/features/projects';
import { MonitorView } from './View';

const meta = {
  title: 'Pages/Monitor',
  component: MonitorPageStory,
  parameters: { storyFrame: 'monitor' },
} satisfies Meta<typeof MonitorPageStory>;

type Story = StoryObj<typeof meta>;

function MonitorPageStory({ epicReadFails = false }: { epicReadFails?: boolean }) {
  const fixture = useMemo(() => {
    const value = createMonitorFixture();
    const first = value.tasks.get(1);
    if (first) first.summary.title = 'Mobile drawer example';
    return value;
  }, []);
  const props = useMemo(() => createMonitorFixtureProps(fixture), [fixture]);
  return withMonitorFixtureData(fixture, <MonitorView {...props} />, {
    failEpic: epicReadFails,
  });
}

/** The screen as the app builds it: the data layer reads the Summary, the list is drawn from it. */
function ConnectedProjectStory() {
  const [{ fixture, adapter }] = useState(() => {
    const value = createMonitorFixture();
    return { fixture: value, adapter: createMonitorFixtureAdapter(value) };
  });
  return (
    <MonitorProject
      projectId={fixture.projectId}
      adapter={adapter}
      readResolvers={unconnectedMonitorReadResolvers}
      useBuildReload={() => undefined}
      onNotFound={() => undefined}
    />
  );
}

/** The phone's top bar with a version filter: tasks 1 and 2 are planned for two versions, and the project's release version is v1.8.0. */
function VersionFilterStory() {
  const [{ fixture, adapter }] = useState(() => {
    const value = createMonitorFixture();
    value.summary.project.versions = ['v1.8.0', 'v1.9.0'];
    value.summary.project.releaseVersion = 'v1.8.0';
    const [first, second] = value.summary.tasks;
    if (first) first.plannedVersion = 'v1.8.0';
    if (second) second.plannedVersion = 'v1.9.0';
    return { fixture: value, adapter: createMonitorFixtureAdapter(value) };
  });
  const projects = [{ id: fixture.projectId, name: fixture.projectName, createdAt: '2026-11-01' }];
  return (
    <MonitorProject
      projectId={fixture.projectId}
      adapter={adapter}
      readResolvers={unconnectedMonitorReadResolvers}
      useBuildReload={() => undefined}
      onNotFound={() => undefined}
      header={{
        projects,
        activeProjectId: fixture.projectId,
        projectSwitcher: (
          <ProjectSwitcher
            projects={projects}
            activeProjectId={fixture.projectId}
            onSelect={() => undefined}
          />
        ),
      }}
    />
  );
}

const LONG_PROJECT_NAME = 'customer-support-dashboard-renewal';

/** The phone's top bar at its most crowded: a long project name and a release version, the way the app fills it. */
function CrowdedHeaderStory({ name = LONG_PROJECT_NAME }: { name?: string }) {
  const [{ fixture, adapter }] = useState(() => {
    const value = createMonitorFixture();
    value.summary.project.versions = ['v2.10.0', 'v2.11.0'];
    value.summary.project.releaseVersion = 'v2.10.0';
    return { fixture: value, adapter: createMonitorFixtureAdapter(value) };
  });
  const projects = [{ id: fixture.projectId, name, createdAt: '2026-11-01' }];
  return (
    <MonitorProject
      projectId={fixture.projectId}
      adapter={adapter}
      readResolvers={unconnectedMonitorReadResolvers}
      useBuildReload={() => undefined}
      onNotFound={() => undefined}
      header={{
        projects,
        activeProjectId: fixture.projectId,
        projectSwitcher: (
          <ProjectSwitcher
            projects={projects}
            activeProjectId={fixture.projectId}
            onSelect={() => undefined}
          />
        ),
      }}
    />
  );
}

/** The phone screen, wired as the app wires it. */
function WiredPhoneStory() {
  const fixture = useMemo(() => createMonitorFixture(), []);
  const props = useMemo(() => createMonitorFixtureProps(fixture), [fixture]);
  return withMonitorFixtureData(fixture, <MonitorView {...props} projectId={fixture.projectId} />);
}

export default meta;

/** The monitor opens the mobile drawer with body, acceptance, history, and epic tabs. */
export const DrawerTabs: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByRole('button', { name: 'Mobile drawer example' }));
    const dialog = within(await within(document.body).findByRole('dialog'));
    const tabs = dialog.getAllByRole('tab');
    await expect(tabs).toHaveLength(5);
    await expect(tabs[0]).toHaveAttribute('aria-selected', 'true');
    await userEvent.click(dialog.getByRole('tab', { name: /History/ }));
    await expect(await dialog.findByText('Created task in Todo.')).toBeInTheDocument();
    await userEvent.click(dialog.getByRole('tab', { name: 'Epic' }));
    await expect(await dialog.findByText('Epic body text')).toBeInTheDocument();
  },
};

/** A read failure offers a retry action inside the epic tab. */
export const EpicReadFailure: Story = {
  args: { epicReadFails: true },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(await canvas.findByRole('button', { name: 'Mobile drawer example' }));
    const dialog = within(await within(document.body).findByRole('dialog'));
    await userEvent.click(dialog.getByRole('tab', { name: 'Epic' }));
    await expect(await dialog.findByText('Could not load the details')).toBeInTheDocument();
    await expect(dialog.getByRole('button', { name: 'Retry' })).toBeEnabled();
  },
};

/** A finger on `target`, as a touch event. The lanes watch touch events for the pull. */
function touch(type: 'touchstart' | 'touchmove' | 'touchend', target: Element, y: number) {
  const point = new Touch({ identifier: 1, target, clientX: 100, clientY: y });
  target.dispatchEvent(
    new TouchEvent(type, {
      bubbles: true,
      cancelable: true,
      touches: type === 'touchend' ? [] : [point],
      changedTouches: [point],
    }),
  );
}

/** The whole screen reads its Summary from the data layer; pulling a lane down asks again, and no refresh button is left. */
export const ConnectedProject: StoryObj<typeof ConnectedProjectStory> = {
  render: () => <ConnectedProjectStory />,
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    // The screen opens on Doing; the pulled card is in Todo.
    await userEvent.click(await canvas.findByRole('tab', { name: /Todo/ }));
    const card = await canvas.findByRole('button', { name: 'Todo work item 1' });
    await expect(card).toBeVisible();
    await expect(canvas.queryByRole('button', { name: 'Refresh' })).toBeNull();
    const y = card.getBoundingClientRect().top;
    touch('touchstart', card, y);
    touch('touchmove', card, y + 40);
    touch('touchmove', card, y + 130);
    await expect(await canvas.findByText('Release to refresh')).toBeVisible();
    touch('touchend', card, y + 130);
    await expect(await canvas.findByRole('button', { name: 'Todo work item 1' })).toBeVisible();
  },
};

const body = () => within(document.body);

/**
 * Checks that the top bar's items, the logo, the project and the version, are spaced
 * evenly: the same gap between every pair, the same room at the left and the right edge, and the
 * project taking what the others leave, so the group fills the bar.
 */
async function expectEvenGroup(header: HTMLElement, rest: HTMLElement[]) {
  const bar = header.getBoundingClientRect();
  const style = getComputedStyle(header);
  const gap = Number.parseFloat(style.columnGap);
  const logo = header.querySelector('.header__app') as Element;
  const boxes = [logo, ...rest].map((item) => item.getBoundingClientRect());
  const gaps = boxes.slice(1).map((box, index) => box.left - (boxes[index] as DOMRect).right);
  for (const between of gaps) await expect(Math.abs(between - gap)).toBeLessThanOrEqual(1);
  const left = (boxes[0] as DOMRect).left - bar.left;
  const right = bar.right - (boxes.at(-1) as DOMRect).right;
  await expect(Math.abs(left - right)).toBeLessThanOrEqual(1);
  await expect(left).toBeGreaterThanOrEqual(Number.parseFloat(style.paddingLeft) - 0.5);
  await expect(Number.parseFloat(style.paddingLeft)).toBeGreaterThan(0);
}

/**
 * Checks the crowded top bar: one line, the items side by side without overlap and inside the bar,
 * the name cut with an ellipsis, the version whole, and 44px finger targets.
 */
async function expectRoomyHeader(canvasElement: HTMLElement, version: string) {
  const canvas = within(canvasElement);
  const header = canvasElement.querySelector<HTMLElement>('.monitor-shell > .header');
  if (!header) throw new Error('the top bar is missing');
  const switcher = await canvas.findByRole('button', { name: LONG_PROJECT_NAME });
  const filter = await canvas.findByRole('button', { name: `Version filter: ${version}` });
  const bar = header.getBoundingClientRect();
  await expect(bar.height).toBeLessThanOrEqual(53);
  const items = [header.querySelector('.header__app'), switcher, filter].map((item) =>
    (item as Element).getBoundingClientRect(),
  );
  for (const [index, box] of items.entries()) {
    await expect(box.left).toBeGreaterThanOrEqual(bar.left - 0.5);
    await expect(box.right).toBeLessThanOrEqual(bar.right + 0.5);
    const next = items[index + 1];
    if (next) await expect(box.right).toBeLessThanOrEqual(next.left);
  }
  await expectEvenGroup(header, [switcher, filter]);
  // The logo takes the size S height of the selectors beside it (a phone viewport draws the project
  // selector at size S; a Story's wide viewport draws it at M), on the same centre line.
  const logo = (header.querySelector('.header__logo') as HTMLElement).getBoundingClientRect();
  const selector = switcher.getBoundingClientRect();
  const sizeS = Number.parseFloat(getComputedStyle(header).getPropertyValue('--btn-s-h'));
  await expect(logo.height).toBe(sizeS);
  await expect(logo.width).toBe(sizeS);
  await expect(logo.top + logo.height / 2).toBeCloseTo(selector.top + selector.height / 2, 0);
  // The name gives way; the version does not.
  const name = switcher.querySelector<HTMLElement>('.project-switcher__name') as HTMLElement;
  await expect(name.scrollWidth).toBeGreaterThan(name.clientWidth);
  const value = filter.querySelector<HTMLElement>('.ver-head__value') as HTMLElement;
  await expect(value.scrollWidth).toBeLessThanOrEqual(value.clientWidth);
  // The drawn 32px buttons keep a 44px target.
  for (const control of [switcher, filter]) {
    const target = getComputedStyle(control, '::after');
    await expect(control.offsetHeight - 2 * Number.parseFloat(target.top)).toBeGreaterThanOrEqual(
      44,
    );
  }
}

/** The crowded top bar at 320px: the long name gives way with an ellipsis; nothing wraps or overlaps. */
export const HeaderCrowded: StoryObj<typeof CrowdedHeaderStory> = {
  render: () => <CrowdedHeaderStory />,
  globals: { locale: 'en', width: 'phone-320' },
  play: async ({ canvasElement }) => {
    await expectRoomyHeader(canvasElement, 'v2.10.0');
  },
};

/** The same bar at 390px shows more of the name. */
export const HeaderCrowdedWide: StoryObj<typeof CrowdedHeaderStory> = {
  render: () => <CrowdedHeaderStory />,
  globals: { locale: 'en', width: 'phone-390' },
  play: async ({ canvasElement }) => {
    await expectRoomyHeader(canvasElement, 'v2.10.0');
  },
};

/** A short project name does not move the other items: the bar is still evenly spaced edge to edge. */
export const HeaderShortName: StoryObj<typeof CrowdedHeaderStory> = {
  render: () => <CrowdedHeaderStory name="web" />,
  globals: { locale: 'en', width: 'phone-390' },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const header = canvasElement.querySelector<HTMLElement>('.monitor-shell > .header');
    if (!header) throw new Error('the top bar is missing');
    const switcher = await canvas.findByRole('button', { name: 'web' });
    const filter = await canvas.findByRole('button', { name: 'Version filter: v2.10.0' });
    await expectEvenGroup(header, [switcher, filter]);
    // A short name does not leave room around the group: the project is wider than its text.
    await expect(switcher.getBoundingClientRect().width).toBeGreaterThan(100);
  },
};

/** The crowded bar in Japanese and the dark theme. */
export const HeaderCrowdedJapaneseDark: StoryObj<typeof CrowdedHeaderStory> = {
  render: () => <CrowdedHeaderStory />,
  globals: { locale: 'ja', width: 'phone-320', mode: 'dark' },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const switcher = await canvas.findByRole('button', { name: LONG_PROJECT_NAME });
    const header = canvasElement.querySelector<HTMLElement>('.monitor-shell > .header');
    if (!header) throw new Error('the top bar is missing');
    await expect(header.getBoundingClientRect().height).toBeLessThanOrEqual(53);
    const filter = header.querySelector<HTMLElement>('.ver-head') as HTMLElement;
    await expectEvenGroup(header, [switcher, filter]);
  },
};

/**
 * The top bar shows the logo alone and a version filter that starts on the release version. Its
 * sheet filters, lists versions and offers the release button, and the Backlog
 * and unplanned cards stay when a version is chosen.
 */
export const VersionFilterSheet: StoryObj<typeof VersionFilterStory> = {
  render: () => <VersionFilterStory />,
  globals: { locale: 'en', viewport: { value: 'mobile1' } },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const filter = await canvas.findByRole('button', { name: 'Version filter: v1.8.0' });
    await expect(filter).toBeVisible();
    // The service name is only for screen readers.
    await expect(canvasElement.querySelector('.header__app .visually-hidden')).not.toBeNull();
    await userEvent.click(await canvas.findByRole('tab', { name: /Todo/ }));
    await expect(await canvas.findByRole('button', { name: 'Todo work item 1' })).toBeVisible();
    await expect(canvas.queryByRole('button', { name: 'Todo work item 2' })).toBeNull();
    await expect(canvas.getByRole('button', { name: 'Todo work item 4' })).toBeVisible();

    await userEvent.click(filter);
    await expect(await body().findByLabelText('New version')).toBeVisible();
    await expect(body().getByRole('radio', { name: /v1\.8\.0/ })).toBeChecked();
    // The shown version is the release version, so there is nothing to make.
    await expect(body().queryByRole('button', { name: /the release version$/ })).toBeNull();
    await userEvent.click(body().getByRole('radio', { name: 'All' }));
    await expect(await canvas.findByRole('button', { name: 'Version filter: All' })).toBeVisible();
    await expect(await canvas.findByRole('button', { name: 'Todo work item 2' })).toBeVisible();
  },
};

/** The bar's Lamp item shows the Lamp screen in place of the lanes; Board brings the lanes back. */
export const BarLamp: StoryObj<typeof WiredPhoneStory> = {
  globals: { locale: 'en' },
  render: () => <WiredPhoneStory />,
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const nav = canvas.getByRole('navigation', { name: 'Main navigation' });
    await expect(
      within(nav)
        .getAllByRole('button')
        .map((item) => item.textContent),
    ).toEqual(['Board', 'Lamp', 'Archive', 'Settings']);
    await userEvent.click(within(nav).getByRole('button', { name: 'Lamp' }));
    await expect(await canvas.findByRole('region', { name: 'Lamp' })).toBeInTheDocument();
    await expect(canvas.queryAllByRole('tab')).toHaveLength(0);
    await userEvent.click(within(nav).getByRole('button', { name: 'Board' }));
    await expect(canvas.queryByRole('region', { name: 'Lamp' })).toBeNull();
  },
};

/**
 * A sheet opened from the bar stands on the bar: the bar is in front of the sheet and its backdrop and
 * stays tappable, the sheet's surface runs to the bottom of the screen behind it while its content ends at
 * the bar's top, and Board closes the sheet.
 */
export const SheetStandsOnBar: StoryObj<typeof WiredPhoneStory> = {
  globals: { locale: 'en', width: 'phone-390' },
  render: () => (
    <StandaloneInsets>
      <div className="app" data-layout="mobile">
        <WiredPhoneStory />
      </div>
    </StandaloneInsets>
  ),
  play: async ({ canvasElement }) => {
    const nav = within(canvasElement).getByRole('navigation', { name: 'Main navigation' });
    await userEvent.click(within(nav).getByRole('button', { name: 'Settings' }));
    const sheet = await body().findByRole('dialog', { name: 'Settings' });
    // The sheet slides in: wait for it to rest before measuring.
    await new Promise((resolve) => setTimeout(resolve, 400));
    const navBox = nav.getBoundingClientRect();
    await expect(
      Math.abs(sheet.getBoundingClientRect().bottom - window.innerHeight),
    ).toBeLessThanOrEqual(1);
    const content = sheet.querySelector<HTMLElement>('.mobile-drawer__content') as HTMLElement;
    await expect(content.getBoundingClientRect().bottom).toBeLessThanOrEqual(navBox.top + 0.5);
    await expect(content.getBoundingClientRect().bottom).toBeGreaterThan(navBox.top - 2);
    // The bar is what a tap on its middle reaches, above the sheet's backdrop, and it takes pointer events.
    const centre = [navBox.left + navBox.width / 2, navBox.top + navBox.height / 2] as const;
    await expect(nav.contains(document.elementFromPoint(...centre))).toBe(true);
    await expect(getComputedStyle(nav).pointerEvents).toBe('auto');
    // A tap on Board closes the sheet. The dialog marks the page behind it aria-hidden, so the bar is
    // found by its hidden role; it is still on screen and tappable.
    await userEvent.click(within(nav).getByRole('button', { name: 'Board', hidden: true }));
    await waitFor(() => expect(body().queryByRole('dialog', { name: 'Settings' })).toBeNull());
  },
};

/**
 * While the on-screen keyboard is open the bar is hidden and gives back its room, with or without a
 * sheet, for both keyboard markers; when the keyboard closes the bar returns.
 */
export const BarHiddenWithKeyboard: StoryObj<typeof WiredPhoneStory> = {
  globals: { locale: 'en', width: 'phone-390' },
  render: () => (
    <StandaloneInsets>
      <div className="app" data-layout="mobile">
        <WiredPhoneStory />
      </div>
    </StandaloneInsets>
  ),
  play: async ({ canvasElement }) => {
    const root = document.documentElement;
    const nav = canvasElement.querySelector<HTMLElement>('.phone-nav') as HTMLElement;
    await expect(getComputedStyle(nav).display).not.toBe('none');
    await expect(getComputedStyle(root).getPropertyValue('--phone-nav-height')).not.toBe('0px');
    try {
      for (const marker of ['data-keyboard', 'data-visual-keyboard', 'data-text-focus']) {
        root.setAttribute(marker, '');
        await expect(getComputedStyle(nav).display).toBe('none');
        await expect(getComputedStyle(root).getPropertyValue('--phone-nav-height').trim()).toBe(
          '0px',
        );
        root.removeAttribute(marker);
        await expect(getComputedStyle(nav).display).not.toBe('none');
      }
      // With a sheet open the sheet keeps no strip for the hidden bar.
      await userEvent.click(within(canvasElement).getByRole('button', { name: 'Settings' }));
      const sheet = await body().findByRole('dialog', { name: 'Settings' });
      root.setAttribute('data-keyboard', '');
      await expect(getComputedStyle(nav).display).toBe('none');
      await expect(Number.parseFloat(getComputedStyle(sheet).paddingBottom)).toBe(0);
    } finally {
      root.removeAttribute('data-keyboard');
      root.removeAttribute('data-visual-keyboard');
      root.removeAttribute('data-text-focus');
    }
  },
};

/** Sets the safe-area variables of an iPhone with a Dynamic Island in portrait, which Storybook cannot report through env(). */
function StandaloneInsets({ children, top = 59 }: { children: ReactNode; top?: number }) {
  useLayoutEffect(() => {
    const root = document.documentElement;
    root.style.setProperty('--safe-top', `${top}px`);
    root.style.setProperty('--safe-bottom', '34px');
    return () => {
      root.style.removeProperty('--safe-top');
      root.style.removeProperty('--safe-bottom');
    };
  }, [top]);
  return (
    <>
      {children}
      <div
        aria-hidden="true"
        style={{
          position: 'fixed',
          left: 0,
          right: 0,
          height: top,
          background: 'rgb(0 0 0 / 18%)',
          pointerEvents: 'none',
          zIndex: 2000,
          top: 0,
        }}
      />
      <div
        aria-hidden="true"
        style={{
          position: 'fixed',
          left: 0,
          right: 0,
          height: 34,
          background: 'rgb(0 0 0 / 18%)',
          pointerEvents: 'none',
          zIndex: 2000,
          bottom: 0,
        }}
      />
    </>
  );
}

function iphoneViewport(name: string, width: number, height: number) {
  return { name, styles: { width: `${width}px`, height: `${height}px` }, type: 'mobile' as const };
}

/** Checks that the whole header row sits below the status bar, with a gap,. */
async function expectHeaderBelowStatusBar(canvasElement: HTMLElement, top: number) {
  const header = canvasElement.querySelector<HTMLElement>('.monitor-shell > .header');
  await expect(header).not.toBeNull();
  const rect = (header as HTMLElement).getBoundingClientRect();
  await expect(rect.top).toBeGreaterThanOrEqual(top + 8);
}

function standaloneAt(top: number, name: string): StoryObj<typeof WiredPhoneStory> {
  return {
    name,
    globals: { locale: 'en' },
    render: () => (
      <StandaloneInsets top={top}>
        <div className="app" data-layout="mobile">
          <WiredPhoneStory />
        </div>
      </StandaloneInsets>
    ),
    play: async ({ canvasElement }) => {
      await expectHeaderBelowStatusBar(canvasElement, top);
    },
  };
}

/** A Dynamic Island iPhone (393 by 852, 59px status bar): the header row starts a gap below the bar. */
export const StandaloneIphoneDynamicIsland: StoryObj<typeof WiredPhoneStory> = {
  ...standaloneAt(59, 'Standalone iPhone 393x852'),
  parameters: {
    viewport: { options: { iphone15pro: iphoneViewport('iPhone 15 Pro', 393, 852) } },
  },
  globals: { locale: 'en', viewport: { value: 'iphone15pro' } },
};

/** A notched iPhone (390 by 844, 47px status bar). */
export const StandaloneIphoneNotch: StoryObj<typeof WiredPhoneStory> = {
  ...standaloneAt(47, 'Standalone iPhone 390x844'),
  parameters: {
    viewport: { options: { iphone14: iphoneViewport('iPhone 14', 390, 844) } },
  },
  globals: { locale: 'en', viewport: { value: 'iphone14' } },
};

/** The Home Screen app with the status bar (59px) and the home indicator (34px) kept clear: the header starts below the bar and the bottom dock ends above the indicator. */
export const StandaloneSafeArea: StoryObj<typeof WiredPhoneStory> = {
  globals: { locale: 'en' },
  render: () => (
    <StandaloneInsets>
      {/* The frame the app puts around the phone screen: it must not add the insets a second time. */}
      <div className="app" data-layout="mobile">
        <WiredPhoneStory />
      </div>
    </StandaloneInsets>
  ),
  play: async ({ canvasElement }) => {
    const frame = canvasElement.querySelector<HTMLElement>('.app');
    await expect(Number.parseFloat(getComputedStyle(frame as HTMLElement).paddingTop)).toBe(0);
    await expect(Number.parseFloat(getComputedStyle(frame as HTMLElement).paddingBottom)).toBe(0);
    const shell = canvasElement.querySelector<HTMLElement>('.monitor-shell');
    await expect(shell).not.toBeNull();
    const style = getComputedStyle(shell as HTMLElement);
    await expect(Number.parseFloat(style.paddingTop)).toBeGreaterThanOrEqual(59 + 8);
    // The floating dock keeps its own margin above the home indicator.
    const nav = canvasElement.querySelector<HTMLElement>('.phone-nav');
    await expect(nav).not.toBeNull();
    await expect(
      Number.parseFloat(getComputedStyle(nav as HTMLElement).marginBottom),
    ).toBeGreaterThanOrEqual(34);
    const bottom = (nav as HTMLElement).getBoundingClientRect().bottom;
    await expect(bottom).toBeLessThanOrEqual(window.innerHeight);
  },
};
