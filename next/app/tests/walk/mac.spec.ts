// The window on a Mac: its keyboard, its names, and the keys as its web view
// tells them.
import { expect, test } from '@playwright/test';

test.use({ userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15' });

const tell = (type: 'keydown' | 'keyup', code: string) =>
  [type, code] as const;

test('it begins with the Japanese keyboard of Apple and hears its keys', async ({ page }) => {
  await page.goto('/');
  await expect(page.locator('.layouts button[aria-pressed="true"]')).toHaveAttribute('data-layout', 'mac');
  await page.locator('#ear').click();
  const say = (events: (readonly [string, string])[]) => page.locator('#ear').evaluate((ear, all) => {
    for (const [type, code] of all) ear.dispatchEvent(new KeyboardEvent(type, { code, bubbles: true, cancelable: true }));
  }, events);
  await say([tell('keydown', 'Lang2'), tell('keyup', 'Lang2')]);
  await expect(page.locator('#panel h2')).toContainText('英数');
  // The lamp goes off: only "up" comes.
  await say([tell('keyup', 'CapsLock')]);
  await expect(page.locator('#panel h2')).toContainText('Caps');
});
