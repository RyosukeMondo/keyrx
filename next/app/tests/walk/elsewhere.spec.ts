// The file of a profile while others write it, too; and what is said of other
// programs, of a service that is gone, and of what is only viewed.
import type { Page } from '@playwright/test';
import { expect, test } from './page.ts';
import { openService } from './service/open.ts';

const NAME = 'はじめて';
const text = (page: Page) => page.evaluate((name) => window.keyrxDemo?.lab.files.get(name)?.text ?? '', NAME);
const saveOutside = (page: Page, now: string) => page.evaluate(([name, t]) => window.keyrxDemo?.lab.editOutside(name ?? '', t ?? ''), [NAME, now]);
const add = async (page: Page, line: string) => saveOutside(page, `${(await text(page)).trimEnd()}\n${line}\n`);
const pick = async (page: Page, key: string, out: string) => {
  await page.click(`.cap[data-key="${key}"]`);
  if (await page.locator('#panel [data-slot="out"]').count()) await page.click('#panel [data-slot="out"]');
  await page.click(`.chooser [data-out="${out}"]`);
};

test('a rule that was written elsewhere stays, and the window says at once that it is there', async ({ user: { page } }) => {
  await pick(page, 'A', 'Escape');
  await add(page, 'B = "C" # by hand');
  await expect(page.locator('#news')).toContainText('この画面の外で変わりました');
  await expect(page.locator('[data-news="B"]')).toContainText('C');
  await page.click('#apply');
  await add(page, 'G = "H"');
  await expect(page.locator('[data-news="G"]')).toBeVisible();
  await expect(page.locator('#news')).toContainText('いま試しているルールには、まだ入っていません');
  await page.click('#keep');
  await page.click('#seen');
  await expect(page.locator('#news')).toHaveCount(0);
  await expect(page.locator('#running')).toBeFocused();
  const now = await text(page);
  for (const line of ['A = "Escape"', 'B = "C" # by hand', 'G = "H"']) expect(now).toContain(line);
});

test('the same key here and there: one chooses, without a mouse', async ({ user: { page } }) => {
  await pick(page, 'A', 'Escape');
  await add(page, 'A = "Delete"');
  await expect(page.locator('#apply')).toBeDisabled();
  await expect(page.locator('.note')).toContainText('どちらにするか選んでください');
  await page.locator('[data-take="here"]').focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('#conflicts')).toHaveCount(0);
  await expect(page.locator('#running')).toBeFocused();
  await page.click('#apply');
  await page.click('#keep');
  expect(await text(page)).toContain('A = "Escape"');
  expect(await text(page)).not.toContain('A = "Delete"');
});

test('a comment that goes is named before, during and after', async ({ user: { page } }) => {
  await saveOutside(page, 'version = 1\n# mine\n[[keyboard]]\n[keyboard.keys]\nA = "Escape" # for vim\nB = "C"\n');
  await page.click('#seen');
  await page.click('.cap[data-key="A"]');
  await page.click('#panel [data-kind="printed"]');
  await expect(page.locator('.note')).toContainText('注釈が 1行消えます');
  await page.click('#list');
  await expect(page.locator('.comments')).toContainText('5行目 # for vim');
  await page.click('#apply');
  await expect(page.locator('.note')).toContainText('注釈も 1行消えます');
  await page.click('#keep');
  await expect(page.locator('.note')).toContainText('「# for vim」');
  expect(await text(page)).toBe('version = 1\n# mine\n[[keyboard]]\n[keyboard.keys]\nB = "C"\n');
});

test('taking all rules of a profile that is only viewed away says that it switches', async ({ user: { page } }) => {
  await page.click('#profile');
  await page.click('[data-profile="仕事"]');
  await page.click('#start');
  await expect(page.locator('#start-switches')).toContainText('仕事');
  await expect(page.locator('dialog[open] .comments')).toContainText('#');
});

test('in a narrow window that is scrolled down it is said at the edge, and leads there', async ({ user: { page } }) => {
  await page.setViewportSize({ width: 480, height: 700 });
  await pick(page, 'A', 'Escape');
  await expect(page.locator('#above')).toHaveCount(0);
  await page.locator('#pad').scrollIntoViewIfNeeded();
  await page.evaluate(() => window.scrollTo(0, 500));
  await add(page, 'B = "C"');
  await expect(page.locator('#above')).toContainText('この画面の外で変わりました');
  await page.click('#above');
  await expect(page.locator('#seen')).toBeFocused();
  await expect(page.locator('#seen')).toBeInViewport();
  await expect(page.locator('#above')).toHaveCount(0);
});

test('beside another remapper nothing is called "as printed"', async ({ page }) => {
  await openService(page);
  await page.evaluate(() => window.keyrxService?.wire.remappers(['PowerToys']));
  await page.click('#anyway');
  await expect(page.locator('#also')).toContainText('PowerToys');
  await page.click('#pause');
  await expect(page.locator('.top')).toContainText('PowerToys は動いています');
  await expect(page.locator('body')).not.toContainText('どのキーも刻印どおり');
});

test('a service that is gone: what to do, and nothing of it when it is back', async ({ page }) => {
  await openService(page);
  await pick(page, 'A', 'Escape');
  await page.click('#apply');
  await page.evaluate(() => window.keyrxService?.wire.die());
  await expect(page.locator('[data-notice="offline"]')).toBeVisible();
  await expect(page.locator('body')).not.toContainText('does not answer');
  await page.evaluate(() => window.keyrxService?.wire.live());
  await expect(page.locator('[data-notice="offline"]')).toHaveCount(0);
  await expect(page.locator('.bad')).toHaveCount(0);
  await expect(page.locator('#list')).toHaveText('未反映の変更 1件');
});

test('rules for an application: known, or not known with the reason', async ({ page }) => {
  await openService(page);
  const rules = 'version = 1\n[[keyboard]]\n[keyboard.keys]\nB = "C"\n[[keyboard.when]]\napp = "code*"\n[keyboard.when.keys]\nA = "Escape"\n';
  await page.evaluate((t) => window.keyrxService?.wire.runs('はじめて', t), rules);
  await page.locator('[data-view*="code"]').click();
  await expect(page.locator('[data-app-note="unknown"]').first()).toContainText('理由');
  await page.evaluate(() => { const { wire } = window.keyrxService ?? {}; if (wire) { wire.front = null; wire.runs('はじめて', wire.files.get('はじめて')?.text ?? ''); } });
  await expect(page.locator('[data-app-note="known"]').first()).toBeVisible();
});
