import type { Page } from '@playwright/test';
import { expect, test } from '../helpers/fixtures';
import { cliOk, mainProject, nextTaskId, resetBoard } from '../helpers/cli';
import { clearVersions, releaseVersion, plannedVersions, planTask, seedVersions } from '../helpers/versions';

// The phone half of the planned-version spec (card #987); the PC board half moved to board/release-plan.spec.ts.
test.afterEach(() => {
	clearVersions();
});

interface Seed {
	/** The LOGIN epic's tasks: A is planned for v1.8.0, B, C and D are not (D is in Doing). */
	a: number;
	b: number;
	c: number;
	d: number;
	/** A Todo card of no epic, planned for v1.9.0. */
	e: number;
}

/** Two versions, the card layout above, and no release version yet. */
async function seed(release: string | null = null): Promise<Seed> {
	clearVersions();
	resetBoard(mainProject);
	cliOk(mainProject, ['epic', 'add', 'LOGIN', '--name', 'Login work', '--actor', 'human']);
	const first = nextTaskId(mainProject);
	const ids = [0, 1, 2, 3, 4].map((offset) => first + offset);
	const add = (title: string, epic?: string) =>
		cliOk(mainProject, ['add', title, '--assignee', 'ai', '--actor', 'human', ...(epic ? ['--epic', epic] : [])]);
	add('Plan A login screen', 'LOGIN');
	add('Plan B reset mail', 'LOGIN');
	add('Plan C session', 'LOGIN');
	add('Plan D history', 'LOGIN');
	add('Plan E dark theme');
	cliOk(mainProject, ['mv', String(ids[3]), 'doing', '--actor', 'human', '--reason', 'Start']);
	await seedVersions(['v1.8.0', 'v1.9.0'], release);
	await planTask(ids[0] as number, 'v1.8.0');
	await planTask(ids[4] as number, 'v1.9.0');
	const [a, b, c, d, e] = ids as [number, number, number, number, number];
	return { a, b, c, d, e };
}

test('the phone shows the planned version, filters by it, lists a new one and makes the shown one the release version', async ({ page }) => {
	const cards = await seed('v1.8.0');
	await page.setViewportSize({ width: 390, height: 844 });
	await page.goto('/');
	await page.getByRole('tab', { name: /Todo/ }).click();
	await expect(page.locator('.monitor-card', { hasText: 'Plan A login screen' }).locator('.ver-tag')).toContainText('Release version');
	// The tag sits in the date row, at the left of the time.
	const meta = page.locator('.monitor-card', { hasText: 'Plan A login screen' }).locator('.monitor-card__meta');
	await expect(meta.locator('.ver-tag')).toHaveCount(1);
	const [metaTag, metaTime] = await Promise.all([meta.locator('.ver-tag').boundingBox(), meta.locator('.monitor-card__time').boundingBox()]);
	expect(metaTag!.x + metaTag!.width).toBeLessThanOrEqual(metaTime!.x);

	// The top bar shows the logo alone, and the version filter starts on the release version.
	await expect(page.locator('.header__app').getByText('Agent Board')).toHaveClass(/visually-hidden/);
	await expect(page.locator('.header__logo img')).toBeVisible();
	const filter = page.getByRole('button', { name: /^Version filter:/ });
	await expect(filter).toHaveAccessibleName('Version filter: v1.8.0');
	await expect(page.locator('.monitor-card', { hasText: 'Plan E dark theme' })).toHaveCount(0);
	await expect(page.locator('.monitor-card', { hasText: 'Plan C session' })).toHaveCount(1);
	const bar = await page.locator('.monitor-shell > .header').boundingBox();
	const button = await filter.boundingBox();
	expect(button!.x + button!.width).toBeLessThanOrEqual(bar!.x + bar!.width);

	// The sheet lists a new version without changing the filter or the release version, and the release version is the one shown, so there is no release button.
	await filter.click();
	await page.getByLabel('New version').fill('v2.0.0');
	await page.getByRole('button', { name: 'Add this version to the project' }).click();
	await expect(page.getByRole('radio', { name: /^v2\.0\.0/ })).toBeVisible();
	await expect(page.getByRole('radio', { name: /^v1\.8\.0/ }).locator('..')).toContainText('\u2605');
	await expect(page.getByRole('button', { name: /the release version$/ })).toHaveCount(0);
	await page.keyboard.press('Escape');
	await expect(filter).toHaveAccessibleName('Version filter: v1.8.0');
	expect(await releaseVersion()).toBe('v1.8.0');
	await filter.click();

	// All shows every version's cards again; the Backlog is never filtered.
	await page.getByRole('radio', { name: 'All' }).click();
	await expect(filter).toHaveAccessibleName('Version filter: All');
	await expect(page.locator('.monitor-card', { hasText: 'Plan E dark theme' })).toHaveCount(1);
	expect(cards.e).toBeGreaterThan(0);
	expect(await releaseVersion()).toBe('v1.8.0');

	// Filter by another version and make it the release version from the sheet's last button.
	await filter.click();
	await page.getByRole('radio', { name: /^v1\.9\.0/ }).click();
	await expect(filter).toHaveAccessibleName('Version filter: v1.9.0');
	expect(await releaseVersion()).toBe('v1.8.0');
	await filter.click();
	await page.getByRole('button', { name: 'Make the shown v1.9.0 the release version' }).click();
	await expect.poll(releaseVersion).toBe('v1.9.0');
	await expect(filter).toHaveAccessibleName('Version filter: v1.9.0');
	await filter.click();
	await expect(page.getByRole('radio', { name: /^v1\.9\.0/ }).locator('..')).toContainText('\u2605');
	await expect(page.getByRole('button', { name: /the release version$/ })).toHaveCount(0);
	await page.getByRole('radio', { name: 'All' }).click();
	await page.locator('.monitor-card', { hasText: 'Plan A login screen' }).getByRole('button', { name: 'Plan A login screen' }).click();
	await expect(page.getByText('Planned version')).toHaveCount(0);

	// Nothing overflows sideways, at 320px too.
	for (const width of [390, 320]) {
		await page.setViewportSize({ width, height: 844 });
		expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true);
	}
});
