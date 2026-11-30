import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const css = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');

describe('the run log height', () => {
  const runlog = css('./runlog.css');

  it('takes the height of the card detail panel on a desktop window from one shared token', () => {
    const tokens = css('../../../shared/styles/tokens.css');
    expect(tokens).toMatch(/--detail-panel-height:/);
    expect(runlog).toMatch(
      /\.modal\.surface-modal\.runlog-surface\s*\{[^}]*height: var\(--detail-panel-height\)/,
    );
  });

  it('takes the height of the card detail sheet on a phone from the sheet that defines it', () => {
    const monitor = css('../../../pages/monitor/monitor-screen.css');
    expect(monitor).toMatch(/--detail-sheet-height:\s*calc\(/);
    // The detail sheet is sized by the variable, not by a copy of its formula.
    expect(monitor).toMatch(/height: var\(--detail-sheet-height\)/);
    expect(runlog).toMatch(
      /\.mobile-drawer\.runlog-surface\.mobile-drawer--fit-keyboard\[data-slot="drawer-popup"\]\s*\{[^}]*height: var\(--detail-sheet-height\)/,
    );
  });

  it('leaves the keyboard-open sheet layout to the shared fit-to-keyboard rule', () => {
    expect(runlog).not.toMatch(/data-visual-keyboard/);
  });
});
