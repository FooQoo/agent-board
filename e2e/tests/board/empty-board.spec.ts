import { createEmptyProject, projectId } from '../../helpers/cli';
import { expect, test } from '../../helpers/own-serve';
import { waitForSync } from '../../helpers/ui';

// A project with no cards, on a data area of its own.
test('an empty board shows the lanes with no cards and a hint', async ({ page, ownServe }) => {
  createEmptyProject(ownServe.home, 'Empty Board');
  await page.goto(`/?project=${projectId('Empty Board', ownServe.home)}`);
  await waitForSync(page);
  await expect(page).toHaveTitle('Empty Board - Agent Board');
  await expect(page.getByRole('banner')).toContainText('Empty Board');
  for (const name of ['Todo', 'Doing', 'Done']) {
    const column = page.getByRole('region', { name });
    await expect(column.getByRole('heading', { level: 2 })).toHaveText(name);
    await expect(column.getByText('0', { exact: true })).toBeVisible();
  }
  await expect(page.getByText('No tasks yet.')).toBeVisible();
  await expect(page.getByText('Tasks your agents add will appear here.')).toBeVisible();
  await expect(page.getByRole('contentinfo')).toContainText('0 tasks');
});
