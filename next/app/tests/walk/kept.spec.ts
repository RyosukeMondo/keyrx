// Nothing that was changed goes without a question, and with the keyboard
// alone the question of a trial is where the focus is.
import { expect, test } from './page.ts';
import type { Page } from '@playwright/test';

const change = async (page: Page) => { await page.keyboard.press('CapsLock'); await page.keyboard.press('Escape'); };
const focused = (page: Page) => page.evaluate(() => document.activeElement?.id ?? '');

for (const [when, applies] of [['before it is applied', false], ['while it is on trial', true]] as const) {
  test(`leaving the page asks first: ${when}`, async ({ user: { page } }) => {
    await change(page);
    if (applies) { await page.click('#apply'); await page.waitForSelector('#keep'); }
    const asked = page.waitForEvent('dialog');
    const gone = page.goto('about:blank').catch(() => null);
    const dialog = await asked;
    expect(dialog.type()).toBe('beforeunload');
    await dialog.dismiss();
    await gone;
    await expect(page.locator('#apply')).toBeVisible();
  });
}

test('a trial with the keyboard: the answer has the focus, and one Enter is not two answers', async ({ user: { page } }) => {
  await change(page);
  // The focus goes there with the next picture, which a robot can outrun.
  await expect(page.locator('#pad')).toBeFocused();
  await page.locator('#apply').focus();
  // Held: it repeats on whatever has the focus.
  await page.keyboard.down('Enter');
  await page.waitForSelector('#keep');
  await expect.poll(() => focused(page)).toBe('keep');
  await page.keyboard.down('Enter');
  await page.keyboard.down('Enter');
  await page.keyboard.up('Enter');
  await expect(page.locator('#keep')).toBeVisible();
  await page.keyboard.press('Tab');
  expect(await focused(page)).toBe('back');
  await page.keyboard.press('Enter');
  await expect(page.locator('.trial')).toHaveCount(0);
  await expect.poll(() => focused(page)).toBe('running');
});

test('who types into the field when a trial ends goes on there', async ({ page }) => {
  await page.goto('./?trial=1');
  await page.waitForSelector('body[data-ready="yes"]');
  await change(page);
  await page.click('#apply');
  await page.click('#pad');
  await expect(page.locator('.trial')).toHaveCount(0);
  expect(await focused(page)).toBe('pad');
});
