// Statements that need a real page: the clock, the focus, a new look at it.
// Each of these was false before (third walk of a first-time user).
import type { Page } from '@playwright/test';
import { expect, test } from './page.ts';
import { startRecording } from './recording.ts';

const tapHold = async (page: Page) => {
  await page.click('.cap[data-key="CapsLock"]');
  await page.click('[data-kind="tap_hold"]');
  await page.click('[data-slot="hold"]');
  await page.click('.chooser [data-out="LCtrl"]');
};

test('what is typed into the window is not in the recording, and Pause still ends it', async ({ user: { page } }) => {
  await page.click('#record');
  await startRecording(page);
  await page.click('[data-source="try"]');
  await page.click('#pad');
  for (const key of ['KeyS', 'KeyE', 'KeyC']) await page.keyboard.press(key);
  await expect(page.locator('#rows > li')).toHaveCount(3);
  await expect(page.locator('#recording')).toContainText('（0キー、長くてあと10分）');
  await page.click('[data-source="record"]');
  await page.keyboard.press('KeyQ');
  await expect(page.locator('#rows > li')).toHaveCount(1);
  await expect(page.locator('#recording')).toContainText('（1キー、');
  await page.click('[data-source="try"]');
  await page.click('#pad');
  await page.keyboard.press('Pause');
  await expect(page.locator('.recording')).toHaveCount(0);
  // Also from the list of the field: it was said that all is erased.
  await expect(page.locator('#rows')).toHaveCount(0);
});

test('after saving it is said where the file is, not "only in memory"', async ({ user: { page } }) => {
  await page.click('#record');
  await startRecording(page);
  await page.keyboard.press('KeyQ');
  await expect(page.locator('#recording')).toContainText('メモリにだけ');
  await page.click('#save');
  const [file] = await Promise.all([page.waitForEvent('download'), page.click('#save-file')]);
  await expect(page.locator('#recording')).toContainText(file.suggestedFilename());
  await expect(page.locator('#recording')).not.toContainText('だけ');
  await page.click('#stop');
  await expect(page.locator('.note')).toContainText('消しました');
  await expect(page.locator('.note')).not.toContainText('保存しました');
});

test('a click on a blank, and the next real key fills it', async ({ user: { page } }) => {
  await page.keyboard.press('CapsLock');
  await page.keyboard.press('Escape');
  await page.click('[data-slot="out"]');
  await expect(page.locator('#ear')).toBeFocused();
  await expect(page.locator('.chooser')).toContainText('実物のキーを押すか、下から');
  await page.keyboard.press('KeyB');
  await expect(page.locator('#panel h2')).toHaveText(/Caps を押すと .*B になる/);
  // With Tab and Enter the list below is next, and nothing promises more.
  await page.focus('[data-slot="out"]');
  await page.keyboard.press('Enter');
  await expect(page.locator('.chooser button').first()).toBeFocused();
  await expect(page.locator('.chooser')).toContainText('「きめる」の欄をクリック');
});

// A screen reader moves the focus without a click and without Tab.
test('on a slow computer nothing takes the focus from where somebody went', async ({ user: { page } }) => {
  await page.keyboard.press('CapsLock');
  await page.keyboard.press('Escape');
  await page.click('[data-slot="out"]');
  await expect(page.locator('#ear')).toBeFocused();
  await page.evaluate(() => {
    const draw = window.requestAnimationFrame.bind(window);
    window.requestAnimationFrame = (then) => window.setTimeout(() => draw(then), 400);
  });
  await page.keyboard.press('KeyB');
  await page.focus('[data-slot="out"]');
  await page.waitForTimeout(800);
  await expect(page.locator('[data-slot="out"]')).toBeFocused();
});

test('a number that cannot be is refused with a word, a long one is explained', async ({ user: { page } }) => {
  await tapHold(page);
  const at = page.locator('#after');
  for (const bad of ['0', '20000', '']) {
    await at.fill(bad);
    await at.press('Enter');
    await expect(page.locator('.timing [role="alert"]')).toContainText('1 から 9999 まで');
    await expect(page.locator('.timing [role="alert"]')).toContainText('いまは 200 のまま');
    await expect(page.locator('[data-slot="after"]')).toContainText('200');
  }
  await at.fill('9999');
  await at.press('Enter');
  await expect(page.locator('.timing [role="alert"]')).toHaveCount(0);
  await expect(page.locator('.timing')).toContainText('とても長い時間です');
  await expect(page.locator('.timing')).toContainText('9.999 秒');
});

test('the bar says what the engine decided, not what the clock would', async ({ user: { page } }) => {
  await tapHold(page);
  await page.click('#pad');
  await page.keyboard.down('CapsLock');
  await expect(page.locator('.timing')).toContainText('「押し続け」になりました');
  await page.keyboard.up('CapsLock');
  await expect(page.locator('.timing')).toContainText('離しました');
  // Another key typed meanwhile decides it long before the limit.
  await page.locator('#after').fill('5000');
  await page.locator('#after').press('Enter');
  await page.click('#pad');
  await page.keyboard.down('CapsLock');
  await expect(page.locator('.timing')).toContainText('今離すと「軽く」');
  await page.keyboard.press('KeyA');
  await expect(page.locator('.timing')).toContainText('「押し続け」になりました');
  await page.keyboard.up('CapsLock');
});

test('rules that were kept are there after a new look at the page', async ({ user: { page } }) => {
  await page.keyboard.press('CapsLock');
  await page.keyboard.press('Escape');
  await page.click('#apply');
  await page.click('#keep');
  await expect(page.locator('.note')).toContainText('読み込み直しても');
  await page.reload();
  await page.waitForSelector('body[data-ready="yes"]');
  await expect(page.locator('.cap[data-key="CapsLock"] .legend')).toHaveText('Esc');
  await expect(page.locator('#running')).toHaveAttribute('data-running', 'same');
  await page.click('#demo');
  await expect(page.locator('dialog')).toContainText('読み込み直しても');
});

test('applying in a pause says that it ends, and the pause comes back', async ({ page }) => {
  await page.goto('./?trial=1.5');
  await page.waitForSelector('body[data-ready="yes"]');
  await page.keyboard.press('CapsLock');
  await page.keyboard.press('Escape');
  await page.click('#pause');
  await expect(page.locator('#apply')).toHaveText('再開して、キーボードに反映する');
  await page.click('#apply');
  await expect(page.locator('.trial')).toContainText('前の設定に戻って止まります');
  await expect(page.locator('[data-mode="paused"]')).toBeVisible();
  await expect(page.locator('.note')).toContainText('一時停止も、前のとおりです');
  await expect(page.locator('#running')).toHaveAttribute('data-running', 'nothing');
});

test('the list of keyboards says what works now and what would', async ({ user: { page } }) => {
  await page.click('#keyboard');
  await page.click('[data-own="Desk Keyboard"]');
  await page.click('.cap[data-key="CapsLock"]');
  await expect(page.locator('#ear')).toBeFocused();
  await page.keyboard.press('Escape');
  await page.click('#keyboard');
  const desk = page.locator('dialog .connected li', { hasText: 'Desk Keyboard' });
  await expect(desk).toContainText('いま: すべてのキーボードの割り当て');
  await expect(desk).toContainText('反映すると: 「Desk Keyboard」の割り当て');
  await expect(page.locator('[data-match="Desk Keyboard"]')).toContainText('未反映の変更あり');
  await page.keyboard.press('Escape');
  await page.click('#apply');
  await page.click('#keep');
  await page.click('#keyboard');
  await expect(desk).toContainText('いま: 「Desk Keyboard」の割り当て');
  await expect(desk).not.toContainText('反映すると');
});

test('mistakes in a file are told in the language of the screen', async ({ user: { page } }) => {
  await page.click('#profile');
  await page.click('[data-profile="書きかけ"]');
  await expect(page.locator('.problems')).toContainText('「Escpae」というキーはありません。「Escape」のことですか？');
  await expect(page.locator('.problems [lang="en"]')).toHaveCount(0);
  await expect(page.locator('.problems')).toContainText('設定「はじめて」で動いています');
});

test('nothing moves under the mouse when a field loses the focus', async ({ user: { page } }) => {
  // A button that moves between press and release gets no click at all.
  const places = () => page.evaluate(() => [...document.querySelectorAll<HTMLElement>('main button, main input, .top button')]
    .map((at) => `${at.id || at.dataset['key'] || at.dataset['out'] || at.dataset['slot'] || at.textContent}: ${Math.round(at.getBoundingClientRect().top)}`));
  const steady = async (field: string, moment: string) => {
    await page.focus(field);
    await expect(page.locator(field)).toHaveAttribute('data-on', 'true');
    const before = await places();
    await page.evaluate(() => (document.activeElement as HTMLElement).blur());
    await expect(page.locator(field)).toHaveAttribute('data-on', 'false');
    expect(await places(), moment).toEqual(before);
  };
  for (const language of ['日本語', 'English']) {
    await page.click('#look');
    await page.click(`text=${language}`);
    await page.keyboard.press('Escape');
    for (const [width, height] of [[1440, 900], [1100, 700], [900, 640]] as const) {
      await page.setViewportSize({ width, height });
      for (const key of ['CapsLock', 'Space']) {
        await page.click(`.cap[data-key="${key}"]`);
        for (const kind of ['swap', 'tap_hold', 'shortcut']) {
          await page.click(`[data-kind="${kind}"]`);
          await expect(page.locator('#ear')).toBeFocused();
          await steady('#ear', `${language} ${width} ${key} ${kind}`);
          await steady('#pad', `${language} ${width} ${key} ${kind}, trying`);
        }
      }
    }
  }
});
