import { readFileSync } from 'node:fs';
import { resetPreferenceOrdering } from '../../src/shared/preferences';
import { join, resolve } from 'node:path';
import { cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SettingsDialog, THEME_SWATCHES } from '../../src/features/settings/ui/SettingsDialog';
import { selectLocale } from '../../src/shared/i18n';
import { ACCENTS, applyTheme, MODES, selectTheme } from '../../src/shared/theme';

const COLORS = [
  'Blue',
  'Sky',
  'Cyan',
  'Teal',
  'Green',
  'Lime',
  'Yellow',
  'Orange',
  'Red',
  'Pink',
  'Purple',
  'Gray',
];

function Harness({ initiallyOpen = true }: { initiallyOpen?: boolean }) {
  const [open, setOpen] = useState(initiallyOpen);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Open settings
      </button>
      <SettingsDialog open={open} onOpenChange={setOpen} />
    </>
  );
}

/** Chooses a swatch in the open color theme dialog and saves it. */
async function chooseAndSave(name: string) {
  await userEvent.click(screen.getByRole('radio', { name }));
  await userEvent.click(screen.getByRole('button', { name: 'Save' }));
}

/** Opens the color theme dialog from the settings dialog; the settings behind it are hidden from queries. */
async function openTheme() {
  await userEvent.click(screen.getByRole('button', { name: /^(Change|変更)$/ }));
  return screen.findByRole('dialog', { name: /^(Color theme|カラーテーマ)$/ });
}

function reset() {
  resetPreferenceOrdering();
  window.localStorage.clear();
  selectLocale('en');
  selectTheme({ mode: 'light', accent: 'blue' });
  window.localStorage.clear();
}

beforeEach(reset);
afterEach(() => {
  cleanup();
  reset();
});

describe('SettingsDialog content', () => {
  it('is a modal dialog titled Settings with the language group and one row for the theme', () => {
    render(<Harness />);
    const dialog = screen.getByRole('dialog', { name: 'Settings' });
    expect(within(dialog).getByRole('radiogroup', { name: 'Language' })).toBeTruthy();
    expect(within(dialog).getAllByRole('radio')).toHaveLength(2);
    const row = within(dialog).getByRole('region', { name: 'Color theme' });
    expect(within(row).getByText('Light Blue')).toBeTruthy();
    expect(within(row).getByRole('button', { name: 'Change' })).toBeTruthy();
    expect(
      within(dialog).getByText(
        'The language applies at once. Save to keep the color theme you preview.',
      ),
    ).toBeTruthy();
    expect(within(dialog).getByRole('button', { name: 'Close' })).toBeTruthy();
    expect(within(dialog).queryByRole('button', { name: /save|cancel/i })).toBeNull();
  });

  it('lists all 24 swatches in the fixed order, Light row first, with color-independent names', async () => {
    render(<Harness />);
    const dialog = await openTheme();
    const group = within(dialog).getByRole('radiogroup', { name: 'Color theme' });
    const names = within(group)
      .getAllByRole('radio')
      .map((radio) => radio.getAttribute('aria-label') ?? radio.textContent);
    expect(names).toEqual([
      ...COLORS.map((color) => `Light ${color}`),
      ...COLORS.map((color) => `Dark ${color}`),
    ]);
    expect(within(group).getByText('Light')).toBeTruthy();
    expect(within(group).getByText('Dark')).toBeTruthy();
  });

  it('marks exactly the current theme as selected, with a visible check, and names it', async () => {
    selectTheme({ mode: 'dark', accent: 'purple' });
    render(<Harness />);
    const dialog = await openTheme();
    const group = within(dialog).getByRole('radiogroup', { name: 'Color theme' });
    const checked = within(group)
      .getAllByRole('radio')
      .filter((radio) => radio.getAttribute('aria-checked') === 'true');
    expect(checked.map((radio) => radio.getAttribute('aria-label'))).toEqual(['Dark Purple']);
    expect(checked[0]?.querySelector('svg')).not.toBeNull();
    expect(within(dialog).getByText('Dark Purple')).toBeTruthy();
  });

  it('defaults to Light Blue and English as the current selections', async () => {
    render(<Harness />);
    expect(screen.getByRole('radio', { name: 'English' }).getAttribute('aria-checked')).toBe(
      'true',
    );
    expect(screen.getByRole('radio', { name: '日本語' }).getAttribute('aria-checked')).toBe(
      'false',
    );
    await openTheme();
    expect(screen.getByRole('radio', { name: 'Light Blue' }).getAttribute('aria-checked')).toBe(
      'true',
    );
  });

  it('uses Japanese names and labels after the language changes', async () => {
    render(<Harness />);
    await userEvent.click(screen.getByRole('radio', { name: '日本語' }));
    const dialog = await screen.findByRole('dialog', { name: '設定' });
    expect(
      within(dialog).getByText(
        '言語はすぐに切り替わります。カラーテーマは試してから保存できます。',
      ),
    ).toBeTruthy();
    expect(
      within(within(dialog).getByRole('region', { name: 'カラーテーマ' })).getByText(
        'ライト・ブルー',
      ),
    ).toBeTruthy();
    const theme = await openTheme();
    expect(within(theme).getByRole('radiogroup', { name: 'カラーテーマ' })).toBeTruthy();
    expect(within(theme).getByRole('radio', { name: 'ライト・ブルー' })).toBeTruthy();
    expect(within(theme).getByRole('radio', { name: 'ダーク・グレー' })).toBeTruthy();
  });

  it('keeps the swatch colors in step with the theme tokens of theme.css', () => {
    const css = readFileSync(
      join(resolve(import.meta.dirname, '../..'), 'src/shared/styles/theme.css'),
      'utf8',
    );
    expect(Object.keys(THEME_SWATCHES)).toHaveLength(24);
    for (const mode of MODES) {
      for (const accent of ACCENTS) {
        const rule = css.match(
          new RegExp(
            `:root\\[data-mode="${mode}"\\]\\[data-accent="${accent}"\\][^{]*\\{([^}]*)\\}`,
          ),
        );
        expect(rule, `${mode}/${accent}`).not.toBeNull();
        const accentColor = /--r-accent:\s*([^;]+);/.exec(rule?.[1] ?? '')?.[1];
        expect(THEME_SWATCHES[`${mode}-${accent}`]?.accent.toLowerCase()).toBe(
          accentColor?.toLowerCase(),
        );
      }
    }
  });
});

describe('SettingsDialog selection', () => {
  it('previews the chosen theme without saving it', async () => {
    render(<Harness />);
    await openTheme();
    const tile = screen.getByRole('radio', { name: 'Dark Teal' });
    await userEvent.click(tile);

    expect(tile.getAttribute('aria-checked')).toBe('true');
    expect(document.documentElement.dataset.mode).toBe('dark');
    expect(document.documentElement.dataset.accent).toBe('teal');
    expect(window.localStorage.getItem('agboard.theme')).toBeNull();
  });

  it('keeps and saves the previewed theme on Save, then closes', async () => {
    render(<Harness />);
    await openTheme();
    await chooseAndSave('Dark Teal');

    expect(document.documentElement.dataset.mode).toBe('dark');
    expect(document.documentElement.dataset.accent).toBe('teal');
    expect(document.documentElement.classList.contains('dark')).toBe(true);
    expect(JSON.parse(window.localStorage.getItem('agboard.theme') ?? 'null')).toEqual({
      mode: 'dark',
      accent: 'teal',
    });
    expect(screen.queryByRole('dialog', { name: 'Color theme' })).toBeNull();
  });

  it('leaves the theme unchanged when the dialog is closed or cancelled without saving', async () => {
    render(<Harness />);
    await openTheme();
    await userEvent.click(screen.getByRole('radio', { name: 'Light Orange' }));
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.documentElement.dataset.accent).toBe('blue');

    await userEvent.click(screen.getByRole('button', { name: 'Open settings' }));
    await openTheme();
    await userEvent.click(screen.getByRole('radio', { name: 'Dark Red' }));
    await userEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(document.documentElement.dataset.mode).toBe('light');
    expect(document.documentElement.dataset.accent).toBe('blue');
    expect(window.localStorage.getItem('agboard.theme')).toBeNull();
  });

  it('restores a theme applied by a preferences update during the preview', async () => {
    render(<Harness />);
    await openTheme();
    await userEvent.click(screen.getByRole('radio', { name: 'Dark Orange' }));
    applyTheme({ mode: 'light', accent: 'green' });
    expect(document.documentElement.dataset.accent).toBe('orange');
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(document.documentElement.dataset.mode).toBe('light');
    expect(document.documentElement.dataset.accent).toBe('green');
  });

  it('keeps the dialog open with an alert when the theme cannot be saved', async () => {
    const original = Storage.prototype.setItem;
    Storage.prototype.setItem = () => {
      throw new Error('quota');
    };
    try {
      render(<Harness />);
      await openTheme();
      await chooseAndSave('Light Red');
      expect(document.documentElement.dataset.accent).toBe('red');
      expect(screen.getByRole('dialog', { name: 'Color theme' })).toBeTruthy();
      // The browser copy failed, and the alert shows in the dialog where the choice was made.
      expect(screen.getByRole('alert')).toBeTruthy();
    } finally {
      Storage.prototype.setItem = original;
    }
  });

  it('switches the language immediately, saves agboard.locale, stays open and keeps focus', async () => {
    render(<Harness />);
    const japanese = screen.getByRole('radio', { name: '日本語' });
    await userEvent.click(japanese);

    expect(document.documentElement.lang).toBe('ja');
    expect(window.localStorage.getItem('agboard.locale')).toBe('ja');
    expect(screen.getByRole('dialog', { name: '設定' })).toBeTruthy();
    expect(screen.getByRole('radio', { name: '日本語' }).getAttribute('aria-checked')).toBe('true');
    expect(document.activeElement).toBe(screen.getByRole('radio', { name: '日本語' }));
  });

  it('does not touch the language or the other mode when only one is chosen', async () => {
    render(<Harness />);
    await openTheme();
    await chooseAndSave('Dark Pink');
    expect(window.localStorage.getItem('agboard.locale')).toBeNull();
    expect(document.documentElement.lang).toBe('en');
    expect(screen.queryByRole('dialog')).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Open settings' }));
    await userEvent.click(await screen.findByRole('radio', { name: '日本語' }));
    expect(document.documentElement.dataset.accent).toBe('pink');
    expect(document.documentElement.dataset.mode).toBe('dark');
  });

  it('does not revert a saved selection when the dialog is closed', async () => {
    render(<Harness />);
    await openTheme();
    // Saving closes the theme dialog and returns to the board without reopening Settings.
    await chooseAndSave('Light Orange');
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.documentElement.dataset.accent).toBe('orange');
    await userEvent.click(screen.getByRole('button', { name: 'Open settings' }));
    await openTheme();
    expect(screen.getByRole('radio', { name: 'Light Orange' }).getAttribute('aria-checked')).toBe(
      'true',
    );
  });
});

describe('SettingsDialog keyboard and focus', () => {
  it('moves focus into the dialog on open, to the selected language', async () => {
    render(<Harness />);
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole('radio', { name: 'English' })),
    );
  });

  it('selects a swatch with Space and with Enter', async () => {
    render(<Harness />);
    await openTheme();
    const tile = screen.getByRole('radio', { name: 'Light Cyan' });
    tile.focus();
    await userEvent.keyboard(' ');
    expect(tile.getAttribute('aria-checked')).toBe('true');

    const other = screen.getByRole('radio', { name: 'Dark Lime' });
    other.focus();
    await userEvent.keyboard('{Enter}');
    expect(other.getAttribute('aria-checked')).toBe('true');
    expect(tile.getAttribute('aria-checked')).toBe('false');
    expect(screen.getByRole('dialog', { name: 'Color theme' })).toBeTruthy();
    expect(document.documentElement.dataset.accent).toBe('lime');
    expect(window.localStorage.getItem('agboard.theme')).toBeNull();
  });

  it('opens the theme dialog with the chosen theme focused, closes Settings, and Escape returns focus to the board', async () => {
    selectTheme({ mode: 'dark', accent: 'teal' });
    render(<Harness />);
    const opener = screen.getByRole('button', { name: 'Open settings', hidden: true });
    const theme = await openTheme();
    expect(screen.queryByRole('dialog', { name: 'Settings', hidden: true })).toBeNull();
    await waitFor(() =>
      expect(document.activeElement).toBe(within(theme).getByRole('radio', { name: 'Dark Teal' })),
    );
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).toBeNull();
    await waitFor(() => expect(document.activeElement).toBe(opener));
  });

  it('keeps Tab inside the dialog', async () => {
    render(<Harness />);
    const dialog = screen.getByRole('dialog', { name: 'Settings' });
    await waitFor(() => expect(dialog.contains(document.activeElement)).toBe(true));
    for (let step = 0; step < 12; step++) {
      await userEvent.tab();
      expect(dialog.contains(document.activeElement)).toBe(true);
    }
    for (let step = 0; step < 12; step++) {
      await userEvent.tab({ shift: true });
      expect(dialog.contains(document.activeElement)).toBe(true);
    }
  });

  it('closes with Escape and returns focus to the opener', async () => {
    render(<Harness initiallyOpen={false} />);
    const opener = screen.getByRole('button', { name: 'Open settings' });
    await userEvent.click(opener);
    expect(screen.getByRole('dialog', { name: 'Settings' })).toBeTruthy();
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.activeElement).toBe(opener);
  });

  it('closes with the close button and returns focus to the opener', async () => {
    render(<Harness initiallyOpen={false} />);
    const opener = screen.getByRole('button', { name: 'Open settings' });
    await userEvent.click(opener);
    await userEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.activeElement).toBe(opener);
  });
});

describe('SettingsDialog saving', () => {
  const saved = { locale: 'ja', theme: { mode: 'light', accent: 'blue' }, revision: 1 };

  function stubFetch(status: number) {
    const fetcher = vi.fn(
      async (_url: string, init?: RequestInit) =>
        // Like the server, answer with the saved value after the patch.
        new Response(
          JSON.stringify(
            status === 200
              ? { ...saved, ...JSON.parse(String(init?.body ?? '{}')) }
              : { code: 'preferences_unavailable' },
          ),
          { status, headers: { 'Content-Type': 'application/json' } },
        ),
    );
    vi.stubGlobal('fetch', fetcher);
    return fetcher;
  }

  afterEach(() => vi.unstubAllGlobals());

  it('applies a choice on Save and saves it through the endpoint', async () => {
    const fetcher = stubFetch(200);
    render(
      <SettingsDialog
        open
        onOpenChange={() => {}}
        preferencesEndpoint={{ url: '/api/preferences', token: () => 't' }}
      />,
    );
    await openTheme();
    await userEvent.click(screen.getByRole('radio', { name: 'Dark Purple' }));
    expect(fetcher).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole('button', { name: 'Save' }));
    expect(document.documentElement.dataset.mode).toBe('dark');
    expect(document.documentElement.dataset.accent).toBe('purple');
    await waitFor(() => expect(fetcher).toHaveBeenCalledTimes(1));
    const [url, init] = fetcher.mock.calls[0] ?? [];
    expect(url).toBe('/api/preferences');
    expect(init?.method).toBe('PUT');
    expect(JSON.parse(String(init?.body))).toEqual({ theme: { mode: 'dark', accent: 'purple' } });
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('saves a language choice as locale only', async () => {
    const fetcher = stubFetch(200);
    render(
      <SettingsDialog
        open
        onOpenChange={() => {}}
        preferencesEndpoint={{ url: '/api/preferences' }}
      />,
    );
    await userEvent.click(screen.getByRole('radio', { name: '日本語' }));
    await waitFor(() => expect(fetcher).toHaveBeenCalledTimes(1));
    expect(JSON.parse(String(fetcher.mock.calls[0]?.[1]?.body))).toEqual({ locale: 'ja' });
  });

  it('keeps the dialog open and shows the save error when the save fails', async () => {
    stubFetch(500);
    render(
      <SettingsDialog
        open
        onOpenChange={() => {}}
        preferencesEndpoint={{ url: '/api/preferences' }}
      />,
    );
    await openTheme();
    await chooseAndSave('Light Red');
    expect(await screen.findByRole('alert')).toBeTruthy();
    expect(screen.getByRole('dialog', { name: 'Color theme' })).toBeTruthy();
  });

  it('follows a preferences event that changes the page while it is open', async () => {
    render(<SettingsDialog open onOpenChange={() => {}} />);
    document.documentElement.dataset.mode = 'dark';
    document.documentElement.dataset.accent = 'pink';
    await waitFor(() =>
      expect(
        within(screen.getByRole('region', { name: 'Color theme' })).getByText('Dark Pink'),
      ).toBeTruthy(),
    );
    const theme = await openTheme();
    expect(
      within(theme).getByRole('radio', { name: 'Dark Pink' }).getAttribute('aria-checked'),
    ).toBe('true');
  });
});
