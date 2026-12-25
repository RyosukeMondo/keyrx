import { readFileSync } from 'node:fs';
import type { Page } from '@playwright/test';
import { expect, pace, test } from './page.ts';
import { startRecording } from './recording.ts';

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
  await expect(page.locator('dialog')).toContainText('使う設定は「はじめて」のまま変わりません');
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
  for (const said of ['メモリだけ', '約2分ぶん', '止めて消す', 'パスワード']) await expect(page.locator('dialog')).toContainText(said);
  await startRecording(page);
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

test('a recording goes on when the rules change and when a trial goes back', async ({ page }) => {
  await page.goto('./?trial=6');
  await page.waitForSelector('body[data-ready="yes"]');
  await page.click('#record');
  await startRecording(page);
  await page.keyboard.press('KeyF');
  await expect(page.locator('#rows > li')).toHaveCount(1);
  await page.click('.cap[data-key="CapsLock"]');
  await page.click('.chooser [data-out="Escape"]');
  await page.click('#apply');
  await expect(page.locator('[data-running]').first()).toHaveAttribute('data-running', 'trial');
  await page.locator('body').press('KeyJ');
  await expect(page.locator('#rows > li')).toHaveCount(2);
  await expect(page.locator('.judged', { hasText: 'ここでルールが変わりました' })).toHaveCount(1);
  await expect(page.locator('.trial')).toHaveCount(0, { timeout: 15_000 });
  await expect(page.locator('.recording')).toBeVisible();
  await expect(page.locator('#rows > li')).toHaveCount(2);
  await page.click('#stop');
  await expect(page.locator('#rows')).toHaveCount(0);
});

test('the keys that are held press no button, before and after the recording begins', async ({ user: { page } }) => {
  await page.focus('#record');
  await page.keyboard.press('Enter');
  await page.focus('#record-start');
  await page.keyboard.press('Enter');
  await expect(page.locator('#hold-keys')).toBeFocused();
  // Even from the button beside it. `down` again is what auto-repeat sends.
  await page.keyboard.press('Tab');
  await expect(page.locator('dialog .ways button')).toBeFocused();
  await page.keyboard.press('Space');
  await expect(page.locator('#hold-keys')).toBeVisible();
  for (let n = 0; n < 35; n += 1) {
    await page.keyboard.down('Enter');
    await page.keyboard.down('Space');
    await page.waitForTimeout(40);
  }
  await page.keyboard.up('Space');
  await page.keyboard.up('Enter');
  // The dialog for saving would open a moment later.
  await page.waitForTimeout(300);
  await expect(page.locator('dialog')).toHaveCount(0);
  await expect(page.locator('#recording')).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(page.locator('#save')).toBeFocused();
});

test('a keyboard gets rules of its own', async ({ user: { page } }) => {
  await page.keyboard.press('CapsLock');
  await page.keyboard.press('Escape');
  await page.click('#keyboard');
  await page.click('[data-own="Travel Keyboard"]');
  await expect(page.locator('#keyboard')).toContainText('「Travel Keyboard」');
  await page.click('[data-key="A"]');
  await expect(page.locator('#ear')).toBeFocused();
  await page.keyboard.press('KeyB');
  await page.click('#list');
  // The keyboard, its two rules, and the rule of all others.
  await expect(page.locator('#changes li')).toHaveCount(4);
  await expect(page.locator('#changes')).toContainText('「Travel Keyboard」だけ: A を押すと B になる');
  await expect(page.locator('#changes')).toContainText('個別設定のないキーボード: Caps を押すと Esc になる');
  await page.click('#keyboard');
  await page.click('[data-match="*"]');
  await expect(page.locator('.cap.changed')).toHaveCount(1);
});

test('a pause is shown and ended', async ({ user: { page } }) => {
  await page.click('#pause');
  await expect(page.locator('[data-mode="paused"]')).toContainText('一時停止中: どのキーも刻印どおり');
  await expect(page.locator('#running')).toHaveAttribute('data-running', 'nothing');
  // The word for a program at rest is not the word for a field that waits.
  await expect(page.locator('#pad')).not.toContainText('停止');
  await page.click('#resume');
  await expect(page.locator('[data-mode="remapping"]')).toBeVisible();
});

test('every word changes with the language, and the reasons do, too', async ({ user: { page } }) => {
  await page.keyboard.press('CapsLock');
  await page.keyboard.press('Escape');
  await page.waitForSelector('#pad:focus');
  await page.keyboard.press('CapsLock');
  await page.click('#look');
  await page.click('text=English');
  await page.click('text=US)');
  await page.keyboard.press('Escape');
  await expect(page.locator('#rows .why')).toContainText('Did what the rule says: “Pressing Caps gives Esc”');
  const text = await page.evaluate(() => document.body.innerText);
  expect(text.replace(/はじめて|同時押し|元/g, '')).not.toMatch(/[\u3040-\u30ff\u4e00-\u9fff]/);
});

test('chords, hands, pauses and applications are read, and what can be changed changes alone', async ({ user: { page } }) => {
  await open(page, '同時押し');
  const chord = page.locator('[data-rule="J+K"]');
  await expect(chord).toContainText('一緒に押すと');
  await expect(page.locator('.cap[data-key="K"]')).toContainText('+J');
  await chord.click();
  await expect(page.locator('#within')).toContainText('60 ミリ秒以内');
  await expect(page.locator('#within')).toContainText('J・K は、1つだけ押した時も、残りのキーを最大 60 ミリ秒待ってから届きます');
  await expect(page.locator('.cap.selected')).toHaveCount(2);
  await page.click('#pad');
  await pace(page, [['+J', 0], ['+K', 10], ['-J', 60], ['-K', 10]]);
  await expect(page.locator('#rows > li[data-key="K"] .why')).toContainText('J との同時押し。働いたルール: 「J + K を一緒に押すと Esc になる」');
  await page.click('.cap[data-key="A"]');
  await page.click('[data-slot="typing"]');
  await expect(page.locator('.chooser')).toContainText('B → 左');
  await page.click('.chooser button:has-text("時間だけ")');
  await page.click('[data-slot="pause"]');
  await page.fill('.chooser input', '120');
  await page.click('.back');
  await expect(page.locator('#list')).toHaveText('未反映の変更 1件');
  await expect(page.locator('[data-rule="A"] .tag')).toHaveText('未反映');
  await page.click('#apply');
  await page.click('#keep');
  await expect(page.locator('#list')).toHaveText('変更はありません');
  const text = await page.evaluate(() => window.keyrxDemo?.lab.files.get('同時押し')?.text ?? '');
  for (const kept of ['pause = 120', 'pause = 150', 'after = 400', 'chord_within = 60', '"J+K" = "Escape"', 'left = ["B"]']) expect(text).toContain(kept);
  await page.locator('[data-view*="code"]').click();
  await expect(page.locator('[data-app-note]').first()).toContainText('ほかのアプリが見えないためです');
});

test('the line at the top never wraps or cuts a name', async ({ user: { page } }) => {
  const wrong = () => page.evaluate(() => [...document.querySelectorAll('.top p, .top b, .top button, .top h1')].filter((at) => {
    const box = at.getBoundingClientRect();
    return box.height > 40 || at.scrollWidth > at.clientWidth + 1 && getComputedStyle(at).overflow === 'hidden' || box.right > innerWidth;
  }).map((at) => at.textContent));
  const check = async (moment: string) => {
    for (const width of [900, 1024, 1100, 1241, 1280, 1366, 1401, 1440, 1920]) {
      await page.setViewportSize({ width, height: 800 });
      expect(await wrong(), `${moment} at ${width}`).toEqual([]);
    }
  };
  await check('at first');
  await page.click('#keyboard');
  await page.click('[data-own="Travel Keyboard"]');
  await check('one keyboard of its own');
  await page.click('#keyboard');
  await page.click('[data-match="*"]');
  await check('the other keyboards');
  await page.click('#record');
  await startRecording(page);
  await check('recording, changed');
  await page.click('#stop');
  await page.click('#pause');
  await check('paused');
  await page.click('#look');
  await page.click('text=English');
  await page.keyboard.press('Escape');
  await check('paused, in English');
});
