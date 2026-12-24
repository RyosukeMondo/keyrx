import { readFileSync } from 'node:fs';
import type { Page } from '@playwright/test';
import { expect, test } from './page.ts';

const open = async (page: Page, name: string) => {
  await page.click('#profile');
  await page.click(`[data-profile="${name}"]`);
};

test('a script is read, opened at its line and copied, never written', async ({ user: { page } }) => {
  const text = () => page.evaluate(() => window.keyrxDemo?.lab.files.get('vim')?.text);
  const before = await text();
  await open(page, 'vim');
  await expect(page.locator('#panel .script')).toContainText('ここでは見るだけで、変えられません');
  await expect(page.locator('[data-rule="H"]')).toContainText('14行目');
  await page.click('[data-key="Space"]');
  await expect(page.locator('[data-kind], .blank')).toHaveCount(0);
  await expect(page.locator('#undo, #start')).toHaveCount(0);
  await page.click('[data-open-script]');
  await expect(page.locator('.code [aria-current]')).toContainText('tap_hold("Space"');
  await page.keyboard.press('Escape');
  await page.click('[data-copy-script]');
  await expect(page.locator('dialog')).toContainText('2つのファイルは、もうつながりません');
  await expect(page.locator('dialog')).toContainText('使う設定はスクリプトのままです');
  await page.click('#copy-make');
  await expect(page.locator('#profile')).toContainText('vim-copy');
  await page.click('[data-key="A"]');
  await expect(page.locator('[data-kind="swap"]')).toBeVisible();
  expect(await text()).toBe(before);
});

test('mistakes are told with file and line, and go when the file is mended', async ({ user: { page } }) => {
  await open(page, '書きかけ');
  await expect(page.locator('.problems li')).toHaveCount(2);
  await expect(page.locator('.problems li').first()).toContainText('書きかけ.toml 7行目');
  await page.evaluate(() => window.keyrxDemo?.lab.editOutside('書きかけ', 'version = 1\n[[keyboard]]\n[keyboard.keys]\nCapsLock = "Escape"\n'));
  await expect(page.locator('.problems')).toHaveCount(0);
  await expect(page.locator('.cap[data-key="CapsLock"]')).toContainText('Esc');
});

test('recording is off, shows while on, asks before saving and hides letters', async ({ user: { page } }) => {
  await open(page, '仕事');
  await page.click('#apply');
  await page.click('#keep');
  await expect(page.locator('.recording')).toHaveCount(0);
  await expect(page.locator('.foot')).toContainText('記録: していません');
  await page.click('#record');
  await page.click('#record-start');
  await expect(page.locator('.recording')).toBeVisible();
  for (const key of ['KeyF', 'KeyS', 'KeyE']) await page.keyboard.press(key);
  await expect(page.locator('#rows > li')).toHaveCount(3);
  await page.click('#save');
  await expect(page.locator('.readable')).toHaveText('FJ変換無変換');
  await expect(page.locator('#save-file')).toBeDisabled();
  await page.check('#agree');
  const [file] = await Promise.all([page.waitForEvent('download'), page.click('#save-file')]);
  const text = readFileSync(await file.path(), 'utf8');
  expect(text).toContain('"F"');
  expect(text).not.toMatch(/"S"|"E"/);
  await page.click('#stop');
  await expect(page.locator('.recording')).toHaveCount(0);
  await expect(page.locator('#rows')).toHaveCount(0);
});

test('a keyboard gets rules of its own', async ({ user: { page } }) => {
  await page.keyboard.press('CapsLock');
  await page.keyboard.press('Escape');
  await page.click('#keyboard');
  await page.click('[data-own="Travel Keyboard"]');
  await expect(page.locator('#keyboard')).toContainText('「Travel Keyboard」だけ');
  await page.click('[data-key="A"]');
  await page.keyboard.press('KeyB');
  await page.click('#list');
  await expect(page.locator('#changes li')).toHaveCount(2);
  await page.click('#keyboard');
  await page.click('[data-match="*"]');
  await expect(page.locator('.cap.changed')).toHaveCount(1);
});

test('a pause is shown and ended', async ({ user: { page } }) => {
  await page.click('#pause');
  await expect(page.locator('[data-mode="paused"]')).toContainText('どのキーも刻印どおり');
  await page.click('#resume');
  await expect(page.locator('[data-mode="remapping"]')).toBeVisible();
});

test('every word changes with the language, and the reasons do, too', async ({ user: { page } }) => {
  await page.keyboard.press('CapsLock');
  await page.keyboard.press('Escape');
  await page.keyboard.press('CapsLock');
  await page.click('#look');
  await page.click('text=English');
  await page.click('text=US)');
  await page.keyboard.press('Escape');
  await expect(page.locator('#rows .why')).toContainText('Did what the rule says: “Pressing Caps gives Esc”');
  const text = await page.evaluate(() => document.body.innerText);
  expect(text.replace(/はじめて|元/g, '')).not.toMatch(/[\u3040-\u30ff\u4e00-\u9fff]/);
});
