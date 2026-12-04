import type { Page } from '@playwright/test';
import { expect, test } from '../../helpers/fixtures';
import { cliOk, mainProject, nextTaskId, resetBoard } from '../../helpers/cli';
import { clearVersions, releaseVersion, plannedVersions, planTask, seedVersions } from '../../helpers/versions';
import { waitForSync, openHeaderItem } from '../../helpers/ui';

// Planned versions on the PC board: the version filter in the header, the tag on a card, the planned version in the
// task's edit dialog, and an epic's tasks planned together in the epic's edit dialog. A project that lists versions
// shows a planned-version tag on every card, so each test takes the versions out again.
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

const card = (page: Page, title: string) => page.getByRole('button', { name: new RegExp(title) });

/** Opens a task's edit dialog from its card. The board may read the project again right after a spec's setup, so the opening is tried again. */
async function openTaskDialog(page: Page, title: string, id: number) {
	const open = page.getByLabel('Task details').getByRole('button', { name: 'Open full screen (task)', exact: true });
	await expect(async () => {
		await card(page, title).click();
		await open.click({ timeout: 3000 });
	}).toPass();
	return page.getByRole('dialog', { name: new RegExp(`^#${id} Task preview`) });
}
const headerMenu = (page: Page) => page.getByRole('button', { name: /^Version filter:/ });

test('filters the board by a version, makes it the release version from the header, plans a task and plans an epic in their edit dialogs', async ({ page }) => {
	const cards = await seed();
	await page.setViewportSize({ width: 1440, height: 900 });
	await page.goto('/');
	await waitForSync(page);

	// The version filter is a menu in the header; with no release version it starts on All. A project that lists versions shows the tag on every card.
	await expect(headerMenu(page)).toHaveAccessibleName('Version filter: All');
	await expect(card(page, 'Plan A login screen')).toContainText('v1.8.0');
	await expect(card(page, 'Plan C session')).toContainText('Unplanned');

	// Type a new version and confirm: it is listed, and neither the filter nor the release version changes.
	await headerMenu(page).click();
	const confirm = page.getByRole('button', { name: 'Add this version to the project' });
	await expect(confirm).toBeDisabled();
	await page.getByLabel('New version').fill('v2.0.0');
	await confirm.click();
	await expect(page.getByRole('radio', { name: /^v2\.0\.0/ })).toBeVisible();
	await expect(headerMenu(page)).toHaveAccessibleName('Version filter: All');
	expect(await releaseVersion()).toBeNull();
	// All is first, then the versions newest first; there is no "No release version" item and no release button while All is shown.
	// A radio's label is its parent's text.
	const listed = await page.getByRole('radio').evaluateAll((radios) => radios.map((radio) => radio.parentElement?.textContent ?? ''));
	expect(listed).toEqual(['All', 'v2.0.0', 'v1.9.0', 'v1.8.0']);
	await expect(page.getByRole('button', { name: /the release version$/ })).toHaveCount(0);

	// Choose a version: the Todo, Doing and Done lanes show that version's cards and the unplanned ones. Nothing is saved.
	await page.getByRole('radio', { name: /^v1\.8\.0/ }).click();
	await expect(headerMenu(page)).toHaveAccessibleName('Version filter: v1.8.0');
	expect(await releaseVersion()).toBeNull();
	await expect(card(page, 'Plan A login screen')).toHaveCount(1);
	await expect(card(page, 'Plan C session')).toHaveCount(1);
	await expect(card(page, 'Plan E dark theme')).toHaveCount(0);

	// Make the shown version the release version: its cards carry the Release version mark and the star marks it in the list.
	await headerMenu(page).click();
	await page.getByRole('button', { name: 'Make the shown v1.8.0 the release version' }).click();
	await expect.poll(releaseVersion).toBe('v1.8.0');
	await expect(headerMenu(page)).toHaveAccessibleName('Version filter: v1.8.0');
	await expect(card(page, 'Plan A login screen')).toContainText('Release version');
	await headerMenu(page).click();
	await expect(page.getByText('\u2605')).toHaveCount(1);
	await expect(page.getByRole('button', { name: /the release version$/ })).toHaveCount(0);
	// All clears the filter again.
	await page.getByRole('radio', { name: 'All' }).click();
	await expect(headerMenu(page)).toHaveAccessibleName('Version filter: All');
	await expect(card(page, 'Plan E dark theme')).toHaveCount(1);
	expect(await plannedVersions()).toMatchObject({ [cards.a]: 'v1.8.0', [cards.e]: 'v1.9.0' });

	// A task's planned version is edited in its edit dialog, and saved with the dialog.
	const taskDialog = await openTaskDialog(page, 'Plan B reset mail', cards.b);
	// One select, like the header's version filter: the release version is an option of its list, with no separate radio.
	await expect(taskDialog.getByRole('radio')).toHaveCount(0);
	await taskDialog.getByRole('button', { name: /^Planned version:/ }).click();
	await expect(page.getByRole('radio', { name: /v1\.8\.0/ })).toBeVisible();
	await page.getByRole('radio', { name: /v1\.9\.0/ }).click();
	expect((await plannedVersions())[cards.b]).toBeNull();
	await taskDialog.getByRole('button', { name: 'Save', exact: true }).click();
	await expect(taskDialog).toHaveCount(0);
	await expect.poll(plannedVersions).toMatchObject({ [cards.b]: 'v1.9.0' });

	// An epic's tasks are planned together in the epic's edit dialog: every task that is not done takes the version.
	await openHeaderItem(page, 'Epics');
	await page.getByRole('list', { name: 'Epics in this project' }).getByRole('listitem').filter({ hasText: 'Login work' }).getByRole('button').first().click();
	await page.getByRole('button', { name: 'Edit epic', exact: true }).click();
	const epicDialog = page.getByRole('dialog', { name: /Epic preview/ });
	const save = epicDialog.getByRole('button', { name: 'Save', exact: true });
	await expect(save).toBeDisabled();
	await epicDialog.getByRole('button', { name: 'Planned versions' }).click();
	await epicDialog.getByRole('button', { name: 'Planned version of the epic: No change' }).click();
	await expect(page.getByRole('radio', { name: 'No change' })).toBeChecked();
	await expect(page.getByRole('radio', { name: 'Release version (v1.8.0)' })).toBeVisible();
	await page.getByRole('radio', { name: 'v1.9.0' }).click();
	await expect(epicDialog.getByRole('button', { name: 'Planned version of the epic: v1.9.0' })).toBeVisible();
	expect(await plannedVersions()).toMatchObject({ [cards.a]: 'v1.8.0', [cards.c]: null });
	await expect(save).toBeEnabled();
	await save.click();
	await expect(epicDialog).toHaveCount(0);
	await expect
		.poll(plannedVersions)
		.toMatchObject({ [cards.a]: 'v1.9.0', [cards.b]: 'v1.9.0', [cards.c]: 'v1.9.0', [cards.d]: 'v1.9.0', [cards.e]: 'v1.9.0' });
});

test('the task dialog refuses to overwrite a change made elsewhere and shows the newer value', async ({ page }) => {
	const cards = await seed('v1.8.0');
	await page.setViewportSize({ width: 1440, height: 900 });
	await page.goto('/');
	await waitForSync(page);
	const dialog = await openTaskDialog(page, 'Plan C session', cards.c);
	await dialog.getByRole('button', { name: /^Planned version:/ }).click();
	await page.getByRole('radio', { name: /v1\.9\.0/ }).click();
	// The task is planned for another version from elsewhere (the CLI, another browser) before the save.
	await planTask(cards.c, 'v1.8.0');
	await dialog.getByRole('button', { name: 'Save', exact: true }).click();
	await expect(dialog.getByRole('alert').filter({ hasText: 'v1.8.0' })).toBeVisible();
	// Nothing was written over it, and the dialog stays open.
	expect((await plannedVersions())[cards.c]).toBe('v1.8.0');
	await expect(dialog).toBeVisible();
});

test('the task dialog lists the versions and Unplanned while no release version is set', async ({ page }) => {
	const cards = await seed(null);
	await page.setViewportSize({ width: 1440, height: 900 });
	await page.goto('/');
	await waitForSync(page);
	const dialog = await openTaskDialog(page, 'Plan C session', cards.c);
	await dialog.getByRole('button', { name: /^Planned version:/ }).click();
	await expect(page.getByRole('radio', { name: 'Unplanned' })).toBeVisible();
	await expect(page.getByText('★')).toHaveCount(0);
});
