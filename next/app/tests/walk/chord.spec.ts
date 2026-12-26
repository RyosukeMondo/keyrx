// Rules for keys pressed together, as somebody makes and changes them.
import { expect, pace, test } from './page.ts';

test('with the mouse and real keys: made, tried, mended, applied', async ({ user: { page } }) => {
  await page.keyboard.press('KeyJ');
  await page.click('[data-gather]');
  await expect(page.locator('#ear')).toBeFocused();
  await expect(page.locator('#ear')).toContainText('一緒に押すキーを押してください');
  await expect(page.locator('[data-gathered]')).toBeDisabled();
  await page.keyboard.press('KeyK');
  await expect(page.locator('.cap[aria-pressed="true"]')).toHaveCount(2);
  await page.click('[data-gathered]');
  await expect(page.locator('#ear')).toContainText('J + K の代わりに出すキーを押してください');
  await expect(page.locator('#ear')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.locator('#pad')).toBeFocused();
  await expect(page.locator('#panel h2')).toContainText('を一緒に押すと');
  await expect(page.locator('.cap[data-key="K"]')).toContainText('+J');
  await pace(page, [['+J', 0], ['+K', 70], ['-J', 30], ['-K', 5]]);
  await expect(page.locator('.offer')).toContainText('同時押しになりませんでした');
  await expect(page.locator('.offer')).toContainText('その代わり');
  await page.click('[data-offer]');
  await expect(page.locator('#rows .then').first()).toContainText('Esc');
  await page.click('#list');
  await expect(page.locator('#changes [data-within]')).toContainText('← 50 ミリ秒');
  await page.click('#apply');
  await page.click('#keep');
  await expect(page.locator('#list')).toHaveText('変更はありません');
  const text = await page.evaluate(() => window.keyrxDemo?.lab.files.get('はじめて')?.text ?? '');
  expect(text).toContain('"J+K" = "Escape"');
  expect(text).toMatch(/chord_within = (80|90)/);
});

test('without the mouse: other keys, then removed', async ({ user: { page } }) => {
  await page.click('#profile');
  await page.click('[data-profile="同時押し"]');
  await page.focus('[data-rule="J+K"]');
  await page.keyboard.press('Enter');
  await expect(page.locator('#panel h2')).toBeFocused();
  await page.focus('[data-slot="key"]');
  await page.keyboard.press('Enter');
  await expect(page.locator('#panel h2')).toBeFocused();
  await expect(page.locator('#panel h2')).toHaveText('一緒に押すキーを選ぶ');
  await page.focus('[data-mate="K"]');
  await page.keyboard.press('Enter');
  await expect(page.locator('#panel h2')).toBeFocused();
  await page.focus('.cap[data-key="L"]');
  await page.keyboard.press('Enter');
  // The picture keeps the focus, for the next key.
  await expect(page.locator('.cap[data-key="L"]')).toBeFocused();
  await page.focus('[data-gathered]');
  await page.keyboard.press('Enter');
  await expect(page.locator('#panel [data-first]')).toBeFocused();
  await expect(page.locator('.cap[data-key="L"]')).toContainText('+J');
  await expect(page.locator('.cap[data-key="K"]')).not.toContainText('+J');
  await page.focus('[data-kind="printed"]');
  await expect(page.locator('[data-kind="printed"]')).toHaveText('このルールを消す');
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-chord]')).toHaveCount(0);
  await expect(page.locator('#panel h2')).toContainText('J');
});
