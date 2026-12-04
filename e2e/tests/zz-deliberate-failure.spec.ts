import { expect, test } from '../helpers/fixtures';

// Temporary: proves that a failure shows as an annotation and uploads its report. Removed before merging.
test('a deliberate failure shows as an annotation', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'This heading does not exist' })).toBeVisible({ timeout: 2_000 });
});
