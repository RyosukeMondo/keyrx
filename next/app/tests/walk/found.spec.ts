// What a first-time user ran into; each of these failed before it was mended.
import type { Page } from '@playwright/test';
import { expect, pace, test } from './page.ts';
import { startRecording } from './recording.ts';

const own = async (page: Page, name: string) => {
  await page.click('#keyboard');
  await page.click(`[data-own="${name}"]`);
};
const capsIs = async (page: Page, key: string) => {
  await page.click('.cap[data-key="CapsLock"]');
  if (await page.locator('#panel [data-slot="out"]').count()) await page.click('#panel [data-slot="out"]');
  await page.click(`.chooser [data-out="${key}"]`);
};
const typed = async (page: Page, ...codes: string[]) => {
  await page.click('#pad');
  for (const code of codes) await page.keyboard.press(code, { delay: 30 });
};
const running = (page: Page) => page.locator('#running');
test('the rules of other keyboards do not count for those without rules of their own', async ({ user: { page } }) => {
  await own(page, 'Desk Keyboard');
  await capsIs(page, 'Escape');
  await own(page, 'Travel Keyboard');
  await capsIs(page, 'Delete');
  await page.click('#apply');
  await page.click('#keep');
  await expect(running(page)).toContainText('「Travel Keyboard」は、この絵のとおり');
  await page.click('#keyboard');
  await page.click('[data-match="*"]');
  await expect(running(page)).toHaveAttribute('data-running', 'unused');
  await expect(running(page).locator('.lamp.on')).toHaveCount(0);
  await expect(page.locator('#keyboard')).toContainText('個別設定のないキーボード');
  await expect(page.locator('#own')).toContainText('Desk Keyboard');
  await expect(page.locator('#own')).toContainText('Travel Keyboard');
  await expect(page.locator('#panel h2')).toHaveText('この割り当てのルール（0個）');
  await page.click('.cap[data-key="CapsLock"]');
  await expect(page.locator('.back')).toContainText('（0個）');
  await page.click('#own button >> nth=0');
  await expect(page.locator('.cap.changed')).toHaveCount(1);
});

test('the trial uses the rules of the keyboard in the picture, also after typing', async ({ user: { page, rows } }) => {
  await capsIs(page, 'Escape');
  await typed(page, 'CapsLock');
  await own(page, 'Travel Keyboard');
  await capsIs(page, 'Delete');
  await typed(page, 'CapsLock');
  expect(await rows()).toEqual([['CapsLock', 'Escape'], ['CapsLock', 'Delete']]);
  await expect(page.locator('.judged').last()).toContainText('「Travel Keyboard」');
  await page.click('#keyboard');
  await page.click('[data-match="*"]');
  await typed(page, 'CapsLock');
  expect((await rows()).at(-1)).toEqual(['CapsLock', 'Escape']);
});

for (const [how, erase] of [
  ['the button for a pause', (page: Page) => page.click('#pause')],
  ['the Pause key', (page: Page) => page.keyboard.press('Pause')],
] as const) {
  test(`${how} erases the recording, as the dialog says`, async ({ user: { page } }) => {
    await page.click('#record');
    await startRecording(page);
    await page.keyboard.press('KeyF');
    await expect(page.locator('#rows > li')).toHaveCount(1);
    await erase(page);
    await expect(page.locator('.recording')).toHaveCount(0);
    await expect(page.locator('#rows')).toHaveCount(0);
    await expect(page.locator('.foot')).toContainText('記録: していません');
  });
}

test('one step back during a trial: every text stays true, and the change can come back', async ({ page }) => {
  await page.goto('./?trial=1.5');
  await page.waitForSelector('body[data-ready="yes"]');
  await capsIs(page, 'Escape');
  await page.click('#apply');
  await expect(running(page)).toHaveAttribute('data-running', 'trial');
  await page.click('#undo');
  await expect(running(page)).toHaveAttribute('data-running', 'trialOther');
  await expect(running(page)).not.toContainText('前のルール');
  await expect(running(page)).not.toContainText('ファイル');
  await expect(page.locator('.note')).toContainText('前の設定に戻しました');
  await expect(page.locator('.note')).not.toContainText('残っています');
  await expect(page.locator('.note')).toContainText('やり直す');
  await page.click('#redo');
  await expect(page.locator('.cap[data-key="CapsLock"] .legend')).toHaveText('Esc');
  await expect(page.locator('#list')).toHaveText('未反映の変更 1件');
});

test('every field for a number takes a whole number', async ({ user: { page } }) => {
  await capsIs(page, 'Escape');
  await page.click('[data-kind="tap_hold"]');
  await page.click('[data-slot="hold"]');
  await page.click('.chooser [data-out="LCtrl"]');
  const field = page.locator('.chooser input[type="number"]');
  await page.click('[data-slot="pause"]');
  await expect(page.locator('.chooser')).toContainText('オフ');
  await field.click();
  // The number on show is a good answer, too.
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-slot="pause"]')).toContainText('150 ミリ秒以内');
  const write = async (at: typeof field, text: string) => {
    await at.click();
    await page.keyboard.press('Control+a');
    await page.keyboard.type(text, { delay: 30 });
    await expect(at).toBeFocused();
    await expect(at).toHaveValue(text);
    await page.keyboard.press('Tab');
  };
  await write(field, '175');
  await expect(page.locator('[data-slot="pause"]')).toContainText('175 ミリ秒以内');
  await write(page.locator('#after'), '230');
  await expect(page.locator('[data-slot="after"]')).toContainText('230');
  await page.click('.kinds summary');
  await page.click('[data-kind="once"]');
  await page.click('.chooser [data-out="LShift"]');
  await page.click('[data-slot="within"]');
  await write(field, '1250');
  await expect(page.locator('[data-slot="within"]')).toContainText('1250 ミリ秒以内');
});

test('the focus does not come late to somebody who has gone elsewhere', async ({ user: { page } }) => {
  await capsIs(page, 'Escape');
  await page.click('[data-kind="tap_hold"]');
  await page.evaluate(() => {
    const draw = window.requestAnimationFrame.bind(window);
    window.requestAnimationFrame = (work) => window.setTimeout(() => draw(work), 400);
  });
  await page.click('[data-slot="pause"]');
  await page.click('#after');
  await page.waitForTimeout(700);
  await expect(page.locator('#after')).toBeFocused();
});

test('a keyboard of its own begins with what it uses, not with what is on view', async ({ user: { page } }) => {
  await capsIs(page, 'Escape');
  await own(page, 'Desk Keyboard');
  await capsIs(page, 'Delete');
  await page.click('#keyboard');
  await expect(page.locator('dialog .connected li', { hasText: 'Travel Keyboard' })).toContainText('個別設定のないキーボードの割り当てを写します');
  await page.click('[data-own="Travel Keyboard"]');
  await expect(page.locator('.cap[data-key="CapsLock"] .legend')).toHaveText('Esc');
});

test('a chord that came too late is named, with how late it was', async ({ user: { page } }) => {
  await page.click('#profile');
  await page.click('[data-profile="同時押し"]');
  await pace(page, [['+J', 0], ['+K', 120], ['-J', 60], ['-K', 60]]);
  const why = page.locator('#rows > li[data-key="K"] .why');
  await expect(why).toContainText('「J + K を一緒に押すと Esc になる」');
  await expect(why).toContainText(/1[2-9]\d ミリ秒後/);
  await expect(why).toContainText('60 ミリ秒以内');
  await expect(why).not.toContainText('ルールはない');
});

test('that rules for an application do not work yet is said where they are', async ({ user: { page } }) => {
  await page.click('#profile');
  await page.click('[data-profile="同時押し"]');
  const tab = page.locator('[data-view*="code"]');
  await expect(tab).toContainText('まだ働きません');
  await page.click('#apply');
  await page.click('#keep');
  await tab.click();
  await expect(running(page).locator('.lamp.on')).toHaveCount(0);
  await expect(page.locator('.work [data-app-note]')).toBeInViewport();
});

test('the question of a trial moves nothing', async ({ user: { page } }) => {
  // Another key each time: what was kept before is not asked about again.
  for (const [width, height, key] of [[1440, 900, 'Escape'], [1100, 700, 'Delete'], [900, 640, 'Tab']] as const) {
    await page.setViewportSize({ width, height });
    await capsIs(page, key);
    const top = async (at: string) => (await page.locator(at).boundingBox())?.y;
    const before = [await top('#board'), await top('#apply')];
    await page.click('#apply');
    await expect(page.locator('.trial')).toBeVisible();
    expect([await top('#board'), await top('#apply')], `${width}`).toEqual(before);
    await page.click('#keep');
    await expect(page.locator('.trial')).toHaveCount(0);
  }
});

test('a key under a held Ctrl is shown with it', async ({ user: { page } }) => {
  await capsIs(page, 'LCtrl');
  await pace(page, [['+CapsLock', 0], ['+C', 60], ['-C', 60], ['-CapsLock', 60], ['+C', 60], ['-C', 60]]);
  await expect(page.locator('#rows > li .got')).toHaveText(['左Ctrl', 'Ctrl + C', 'C']);
});

test('the slider and the bar below have one scale', async ({ user: { page } }) => {
  await capsIs(page, 'Escape');
  await page.click('[data-kind="tap_hold"]');
  const at = await page.evaluate(() => {
    const slider = document.querySelector<HTMLInputElement>('.timing input[type="range"]');
    const mark = document.querySelector('.meter em');
    if (!slider || !mark) return null;
    const thumb = 16;
    const box = slider.getBoundingClientRect();
    const share = (Number(slider.value) - Number(slider.min)) / (Number(slider.max) - Number(slider.min));
    const line = mark.getBoundingClientRect();
    return Math.abs(box.left + thumb / 2 + share * (box.width - thumb) - (line.left + line.width / 2));
  });
  expect(at).toBeLessThan(2);
});

test('the page says what is only a demo, and its file viewer is no editor', async ({ user: { page } }) => {
  await page.setViewportSize({ width: 900, height: 640 });
  await expect(page.locator('.foot')).toContainText('この見本では動きません');
  await page.click('#demo');
  await expect(page.locator('dialog')).toContainText('本物のキーボード');
  await page.keyboard.press('Escape');
  await page.click('#profile');
  await page.click('[data-profile="vim"]');
  await page.click('[data-open-script]');
  await expect(page.locator('.note')).not.toContainText('エディタで開きました');
});

test('nothing sticks out of the question of a trial, no legend loses its beginning', async ({ user: { page } }) => {
  const out = (box: string, parts: string) => page.evaluate(([outer, inner]) => [...document.querySelectorAll(outer ?? '')].flatMap((at) => {
    const edge = at.getBoundingClientRect();
    return [...at.querySelectorAll(inner ?? '')].filter((part) => {
      const it = part.getBoundingClientRect();
      return it.left < edge.left || it.right > edge.right || it.top < edge.top || it.bottom > edge.bottom;
    }).map((part) => part.textContent);
  }), [box, parts]);
  await page.click('#profile');
  await page.click('[data-profile="同時押し"]');
  await page.locator('[data-view*="code"]').click();
  await expect(page.locator('.cap.long')).not.toHaveCount(0);
  for (const width of [900, 1024, 1100, 1101, 1440]) {
    await page.setViewportSize({ width, height: 600 });
    expect(await out('.cap.long', '.legend'), `legends at ${width}`).toEqual([]);
  }
  await page.click('#apply');
  await expect(page.locator('.trial')).toBeVisible();
  for (const language of ['ja', 'en']) {
    await page.evaluate((to) => window.keyrxDemo?.store.prefs({ language: to as 'ja' | 'en' }), language);
    await expect(page.locator('html')).toHaveAttribute('lang', language);
    for (const width of [900, 1024, 1100, 1101, 1440]) {
      await page.setViewportSize({ width, height: 600 });
      expect(await out('.trial', 'p:not(.sr), button'), `${language} at ${width}`).toEqual([]);
    }
  }
});
