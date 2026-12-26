// What others write into the file is not taken away without a word, in the
// real page: a rule added to a set of keys whose switch goes, and a save
// during a trial.
import type { Page } from '@playwright/test';
import { expect, test } from './page.ts';

const NAME = 'はじめて';
const text = (page: Page) => page.evaluate((name) => window.keyrxDemo?.lab.files.get(name)?.text ?? '', NAME);
const saveOutside = (page: Page, now: string) => page.evaluate(([name, t]) => window.keyrxDemo?.lab.editOutside(name ?? '', t ?? ''), [NAME, now]);
const shot = async (page: Page, name: string) => {
  if (process.env['SHOTS']) await page.screenshot({ path: `${process.env['SHOTS']}/${name}.png`, fullPage: true });
};
const printed = async (page: Page, key: string) => {
  await page.click(`.cap[data-key="${key}"]`);
  await page.click('#panel [data-kind="printed"]');
};

const LAYERS = 'version = 1\n[[keyboard]]\nmatch = "*"\n\n[keyboard.keys]\nCapsLock = { tap = "Escape", hold_layer = "nav" }\n\n# my arrows\n[[keyboard.when]]\nlayer = "nav"\n[keyboard.when.keys]\nH = "Left" # vim\n';
const PLAIN = 'version = 1\n[[keyboard]]\n[keyboard.keys]\n# why A\nA = "B" # mine\nC = "D"\n';

test('a rule added to the file is asked about before its switch goes', async ({ user: { page } }) => {
  await saveOutside(page, LAYERS);
  await page.click('#seen');
  await printed(page, 'CapsLock');
  await saveOutside(page, `${LAYERS}J = "Down" # by hand\n`);
  await expect(page.locator('#conflicts')).toContainText('J');
  await expect(page.locator('#apply')).toBeDisabled();
  await shot(page, '1-layer-asked');
  await page.click('[data-take="here"]');
  await page.click('#list');
  await expect(page.locator('#changes')).toContainText('J');
  await shot(page, '2-layer-list');
  expect(await text(page)).toContain('J = "Down" # by hand');
});

test('a save during a trial: going back has the rule, its comments and the save', async ({ user: { page } }) => {
  await saveOutside(page, PLAIN);
  await page.click('#seen');
  await printed(page, 'A');
  await page.click('#apply');
  await saveOutside(page, `${await text(page)}H = "I"\n`);
  await page.click('#back');
  await expect.poll(() => text(page)).toBe(`${PLAIN}H = "I"\n`);
  await shot(page, '3-trial-back');
  await page.click('#list');
  await shot(page, '4-trial-back-list');
  await page.click('#list');
  await page.click('#undo');
  await expect(page.locator('#list')).toBeDisabled();
});

test('saved in the same lines: what is not back is said and offered', async ({ user: { page } }) => {
  await saveOutside(page, PLAIN);
  await page.click('#seen');
  await printed(page, 'A');
  await page.click('.cap[data-key="C"]');
  await page.click('#panel [data-slot="out"]');
  await page.click('.chooser [data-out="Delete"]');
  await page.click('#apply');
  await saveOutside(page, (await text(page)).replace('C = "Delete"', 'C = "Tab"'));
  await page.click('#back');
  await expect(page.locator('#unreturned')).toContainText('# why A');
  await page.locator('#unreturned').scrollIntoViewIfNeeded();
  await shot(page, '5-not-back');
  await page.click('#put-back');
  // The rules are in the window; the comments are told of until they are read.
  await expect(page.locator('#put-back')).toHaveCount(0);
  await expect(page.locator('#unreturned')).toContainText('# why A');
  await page.click('#leave-file');
  await expect(page.locator('#unreturned')).toHaveCount(0);
  await page.click('#apply');
  await page.click('#keep');
  expect(await text(page)).toContain('A = "B"');
});
