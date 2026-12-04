import { cliOk, mainProject } from '../../helpers/cli';
import { expect, test } from '../../helpers/remote';

// The phone screen keeps following the change feed through the entrance after a task drawer has been opened and
// closed. The drawer holds automatic updates while it is open and for 3 seconds after it closes, and what arrived
// meanwhile is applied then; neither may leave the page stuck. The drawer's close paths on the board itself are in
// phone/drawer-updates.spec.ts.
test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

test('the phone screen follows edits made before, during and after an open drawer', async ({ page, remote }) => {
  const entrance = await remote.start();
  // #14 is a Todo card of the sample board.
  const edit = (title: string) => cliOk(mainProject, ['edit', '14', '--title', title], remote.home);
  await entrance.open(page, remote.phoneUrl(entrance));
  await page.getByRole('tab', { name: /^Todo/ }).click();
  const card = (title: string) =>
    page.getByRole('tabpanel', { name: /^Todo/ }).getByRole('button', { name: title, exact: true });
  await expect(card('Prepare the Windows build')).toBeVisible();

  edit('Before the drawer');
  await expect(card('Before the drawer')).toBeVisible({ timeout: 9_000 });

  for (const round of [1, 2]) {
    await card(round === 1 ? 'Before the drawer' : `After close ${round - 1}`).click();
    const drawer = page.getByRole('dialog');
    await expect(drawer).toBeVisible();
    edit(`While open ${round}`);
    // The edit is held behind the drawer: wait until the serve has it, so the page has been told while the drawer is open.
    await expect
      .poll(async () => {
        const response = await fetch(`${entrance.pcOrigin}/api/projects/${remote.project}/summary`);
        return ((await response.json()) as { tasks: { title: string }[] }).tasks.map((task) => task.title);
      })
      .toContain(`While open ${round}`);
    await drawer.getByRole('button', { name: 'Close details', exact: true }).click();
    await expect(drawer).toBeHidden();
    // What arrived while the drawer was open is applied once the 3 second hold has ended.
    await expect(card(`While open ${round}`)).toBeVisible({ timeout: 9_000 });
    edit(`After close ${round}`);
    await expect(card(`After close ${round}`)).toBeVisible({ timeout: 9_000 });
  }
});
