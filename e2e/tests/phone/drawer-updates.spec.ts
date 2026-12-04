import { cliOk, listTasks, mainHome, mainOrigin, mainProject, projectId } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { openFreshBoard } from '../../helpers/questions';
import { settledBox } from '../../helpers/ui';

// The task drawer of the phone screen holds the board's automatic updates while it is open and for 3 seconds after it
// closes. Every way it closes must release the hold, and what arrived meanwhile must show once it is released. Driven
// with a mouse at phone width on the main serve, with a Todo card of the reset seed.
test.use({ viewport: { width: 390, height: 844 } });

const todoCard = (page: Page, title: string) =>
  page.getByRole('tabpanel', { name: /^Todo/ }).getByRole('button', { name: title, exact: true });

/** Open the board on its Todo lane and the drawer of the first Todo card; returns the card and the drawer. */
async function openFirstTodo(page: Page) {
  await openFreshBoard(page);
  const task = listTasks(mainProject).find((t) => t.taskStatus === 'todo')!;
  await page.getByRole('tab', { name: /^Todo/ }).click();
  await todoCard(page, task.title).click();
  const drawer = page.getByRole('dialog');
  await expect(drawer).toBeVisible();
  return { task, drawer };
}

const closers: Record<string, (page: Page) => Promise<void>> = {
  'the close button': (page) => page.getByRole('button', { name: 'Close details', exact: true }).click(),
  Escape: (page) => page.keyboard.press('Escape'),
  'a tap on the backdrop': (page) => page.mouse.click(195, 20),
  'a swipe down on the handle': async (page) => {
    // The sheet is still sliding in right after it opens; its handle moves until it rests.
    const box = await settledBox(page.getByRole('button', { name: 'Swipe down to close details' }));
    const x = box.x + box.width / 2;
    const y = box.y + box.height / 2;
    await page.mouse.move(x, y);
    await page.mouse.down();
    for (let i = 1; i <= 15; i += 1) await page.mouse.move(x, y + i * 40);
    await page.mouse.up();
  },
  'the ArrowDown key on the handle': async (page) => {
    await page.getByRole('button', { name: 'Swipe down to close details' }).focus();
    await page.keyboard.press('ArrowDown');
  },
};

for (const [name, close] of Object.entries(closers)) {
  test(`updates follow again after the drawer closes by ${name}`, async ({ page }) => {
    const { task, drawer } = await openFirstTodo(page);
    await close(page);
    await expect(drawer).toBeHidden();
    cliOk(mainProject, ['edit', String(task.id), '--title', `After ${name}`]);
    await expect(todoCard(page, `After ${name}`)).toBeVisible({ timeout: 9_000 });
  });
}

test('the phone screen follows an edit made before the drawer opens, one made while it is open once it closes, and one made after', async ({ page }) => {
  await openFreshBoard(page);
  const task = listTasks(mainProject).find((t) => t.taskStatus === 'todo')!;
  const edit = (title: string) => cliOk(mainProject, ['edit', String(task.id), '--title', title]);
  await page.getByRole('tab', { name: /^Todo/ }).click();
  await expect(todoCard(page, task.title)).toBeVisible();

  edit('Before the drawer');
  await expect(todoCard(page, 'Before the drawer')).toBeVisible({ timeout: 9_000 });

  await todoCard(page, 'Before the drawer').click();
  const drawer = page.getByRole('dialog');
  await expect(drawer).toBeVisible();
  edit('While open');
  // The edit is held behind the drawer: wait until the serve has it, so the page has been told while the drawer is open.
  await expect
    .poll(async () => {
      const response = await fetch(`${mainOrigin()}/api/projects/${projectId(mainProject, mainHome())}/summary`);
      return ((await response.json()) as { tasks: { title: string }[] }).tasks.map((t) => t.title);
    })
    .toContain('While open');
  await drawer.getByRole('button', { name: 'Close details', exact: true }).click();
  await expect(drawer).toBeHidden();
  // What arrived while the drawer was open is applied once the 3 second hold has ended.
  await expect(todoCard(page, 'While open')).toBeVisible({ timeout: 9_000 });
  edit('After close');
  await expect(todoCard(page, 'After close')).toBeVisible({ timeout: 9_000 });
});
