import AxeBuilder from '@axe-core/playwright';
import type { Page } from '@playwright/test';
import { expect, test } from './page.ts';
import { startRecording } from './recording.ts';

/** Held just too long for a tap; on a busy machine that takes more than one go. */
const nearHold = (page: Page) => expect(async () => {
  await page.keyboard.press('Space', { delay: 225 });
  await expect(page.locator('.offer')).toBeVisible({ timeout: 300 });
}).toPass();

const outside = (page: Page, line: string) => page.evaluate((more) => {
  const lab = window.keyrxDemo?.lab;
  lab?.editOutside('はじめて', `${lab.files.get('はじめて')?.text.trimEnd() ?? ''}\n${more}\n`);
}, line);

const MOMENTS: Record<string, (page: Page) => Promise<void>> = {
  'the first screen': async () => {},
  'choosing': async (page) => { await page.keyboard.press('Space'); await page.click('[data-kind="tap_hold"]'); },
  'a set of keys': async (page) => { await page.keyboard.press('Space'); await page.click('[data-kind="tap_hold"]'); await page.click('[data-set="own"]'); await page.keyboard.press('KeyH'); await page.keyboard.press('ArrowLeft'); await page.click('#list'); },
  'reasons': async (page) => { await page.click('#pad'); await page.keyboard.press('KeyA'); await page.keyboard.press('KeyB'); await page.click('#rows [aria-expanded]'); },
  'a trial': async (page) => { await page.keyboard.press('CapsLock'); await page.keyboard.press('Escape'); await page.click('#apply'); await page.waitForSelector('.trial'); },
  'many rules': async (page) => { await page.click('#profile'); await page.click('[data-profile="仕事"]'); },
  'one-shot': async (page) => { await page.click('#profile'); await page.click('[data-profile="仕事"]'); await page.click('[data-key="RShift"]'); await page.click('[data-slot="within"]'); },
  'chords': async (page) => { await page.click('#profile'); await page.click('[data-profile="同時押し"]'); await page.click('[data-rule="J+K"]'); },
  'choosing keys to press together': async (page) => { await page.click('#profile'); await page.click('[data-profile="同時押し"]'); await page.click('[data-rule="J+K"]'); await page.click('[data-slot="key"]'); await page.click('.cap[data-key="L"]'); },
  'the time for keys together': async (page) => { await page.click('#profile'); await page.click('[data-profile="同時押し"]'); await page.click('[data-rule="J+K"]'); await page.fill('#within input', '90'); await page.press('#within input', 'Enter'); await page.click('#list'); },
  'hands and pauses': async (page) => { await page.click('#profile'); await page.click('[data-profile="同時押し"]'); await page.click('[data-key="F"]'); await page.click('[data-slot="pause"]'); },
  'an application': async (page) => { await page.click('#profile'); await page.click('[data-profile="同時押し"]'); await page.click('[data-view*="code"]'); },
  'an offer': async (page) => { await page.keyboard.press('Space'); await page.click('[data-kind="tap_hold"]'); await page.click('[data-set="own"]'); await page.keyboard.press('KeyH'); await page.keyboard.press('ArrowLeft'); await page.click('#pad'); await nearHold(page); },
  'a file that was saved elsewhere': async (page) => { await outside(page, 'B = "C" # by hand'); await page.waitForSelector('#news'); },
  'a choice between here and the file': async (page) => { await page.keyboard.press('CapsLock'); await page.keyboard.press('Escape'); await outside(page, 'CapsLock = "Delete"'); await page.waitForSelector('#conflicts'); },
  'comments that go': async (page) => { await page.click('#profile'); await page.click('[data-profile="仕事"]'); await page.click('#start'); await page.waitForSelector('dialog[open] .comments'); },
  'a script': async (page) => { await page.click('#profile'); await page.click('[data-profile="vim"]'); await page.click('[data-key="Space"]'); },
  'mistakes': async (page) => { await page.click('#profile'); await page.click('[data-profile="書きかけ"]'); },
  'profiles': async (page) => page.click('#profile'),
  'keyboards': async (page) => page.click('#keyboard'),
  'running rules': async (page) => page.click('#inspect'),
  'display': async (page) => page.click('#look'),
  'record': async (page) => page.click('#record'),
  'hold two keys': async (page) => { await page.click('#record'); await page.click('#record-start'); await page.waitForSelector('#hold-keys'); },
  'saving': async (page) => { await page.click('#record'); await startRecording(page); await page.click('#save'); },
};

for (const colorScheme of ['light', 'dark'] as const) {
  test.describe(colorScheme, () => {
    test.use({ colorScheme, reducedMotion: 'reduce' } as object);
    for (const [name, moment] of Object.entries(MOMENTS)) {
      test(`axe finds nothing: ${name}`, async ({ user: { page } }) => {
        await moment(page);
        const { violations, passes } = await new AxeBuilder({ page }).analyze();
        expect(passes.length).toBeGreaterThan(10);
        expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`)).toEqual([]);
      });
    }
  });
}

/** What has the focus, in short. */
const focused = (page: Page) => page.evaluate(() => {
  const at = document.activeElement;
  return at?.id || at?.getAttribute('data-key') || at?.getAttribute('data-kind') || at?.getAttribute('data-out') || at?.getAttribute('data-set') || at?.tagName || '';
});

async function tabTo(page: Page, id: string, back = false): Promise<void> {
  for (let i = 0; i < 90; i += 1) {
    if (await focused(page) === id) return;
    await page.keyboard.press(back ? 'Shift+Tab' : 'Tab');
  }
  throw new Error(`Tab does not reach ${id}`);
}

test('Tab passes everything once and is never caught', async ({ user: { page } }) => {
  const seen: string[] = [];
  for (let i = 0; i < 60; i += 1) {
    const now = await page.evaluate(() => {
      const at = document.activeElement;
      if (!at || at === document.body) return '';
      const style = getComputedStyle(at);
      const shown = style.outlineStyle !== 'none' || at.getAttribute('data-on') === 'true';
      const { width, height } = at.getBoundingClientRect();
      return `${at.id || at.textContent?.slice(0, 20) || at.parentElement?.textContent}${shown && width > 0 && height > 0 ? '' : ' WITHOUT A VISIBLE FOCUS'}`;
    });
    if (now === '' && seen.length) break;
    seen.push(now);
    await page.keyboard.press('Tab');
  }
  expect(seen).toEqual(expect.arrayContaining(['ear', 'pad', 'record']));
  expect(seen.filter((s) => s.includes('WITHOUT'))).toEqual([]);
  expect(new Set(seen).size).toBe(seen.length);
  await page.keyboard.press('Shift+Tab');
  expect(await focused(page)).not.toBe('BODY');
});

test('jobs 2 to 5 without a mouse', async ({ user: { page } }) => {
  // 2, on the picture and in the list, not in the listening field.
  await tabTo(page, 'CapsLock');
  await page.keyboard.press('Enter');
  await expect.poll(() => focused(page)).toBe('swap');
  await page.keyboard.press('Enter');
  await tabTo(page, 'Tab');
  await tabTo(page, 'Escape', true);
  await page.keyboard.press('Enter');
  await expect(page.locator('.cap[data-key="CapsLock"]')).toContainText('Esc');
  await expect.poll(() => page.evaluate(() => document.activeElement?.getAttribute('data-slot'))).toBe('out');
  // 3
  await tabTo(page, 'CapsLock', true);
  for (const key of ['ArrowDown', 'ArrowDown', 'ArrowRight', 'ArrowRight', 'ArrowRight', 'ArrowRight']) await page.keyboard.press(key);
  await expect.poll(() => focused(page)).toBe('Space');
  await page.keyboard.press('Enter');
  await tabTo(page, 'tap_hold');
  await page.keyboard.press('Enter');
  await tabTo(page, 'own');
  await page.keyboard.press('Enter');
  await tabTo(page, 'Space', true);
  for (const key of ['ArrowUp', 'ArrowUp', 'ArrowRight']) await page.keyboard.press(key);
  const h = await focused(page);
  await page.keyboard.press('Enter');
  await page.keyboard.press('Enter');
  await tabTo(page, 'Left');
  await page.keyboard.press('Enter');
  await expect(page.locator(`.cap[data-key="${h}"]`)).toContainText('←');
  // 4
  await tabTo(page, 'pad', true);
  await page.keyboard.press('CapsLock');
  await expect(page.locator('#rows .why').last()).toContainText('Caps を押すと Esc になる');
  await page.keyboard.press('Tab');
  expect(await focused(page)).not.toBe('pad');
  // Apply, keep, and 5.
  await tabTo(page, 'apply', true);
  await page.keyboard.press('Enter');
  await expect(page.locator('#keep')).toBeVisible();
  await tabTo(page, 'keep', true);
  await page.keyboard.press('Enter');
  await expect(page.locator('#list')).toHaveText('変更はありません');
  await tabTo(page, 'start');
  await page.keyboard.press('Enter');
  await tabTo(page, 'start-apply');
  await page.keyboard.press('Enter');
  await expect(page.locator('.cap.changed')).toHaveCount(0);
});

test('the Tab key can be tried, and holding Esc leaves then', async ({ user: { page } }) => {
  await page.check('.pad-line input');
  await page.click('#pad');
  await page.keyboard.press('Tab');
  await expect(page.locator('#rows > li[data-key="Tab"]')).toHaveCount(1);
  await expect(page.locator('#pad')).toBeFocused();
  await expect(page.locator('#pad')).toContainText('Esc 長押し');
  await page.keyboard.down('Escape');
  await expect(page.locator('#pad')).not.toBeFocused();
  await page.keyboard.up('Escape');
});

test('at 200 % nothing is wider than the window', async ({ user: { page } }) => {
  await page.setViewportSize({ width: 450, height: 300 });
  const over = () => page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  expect(await over()).toBeLessThanOrEqual(0);
  await page.click('#profile');
  await page.click('[data-profile="仕事"]');
  await page.click('[data-key="F"]');
  expect(await over()).toBeLessThanOrEqual(0);
});

test('a dialog gives the focus back to the button that opened it', async ({ user: { page } }) => {
  await page.click('.cap[data-key="CapsLock"]');
  await page.click('[data-kind="swap"]');
  // The field listens from the next picture on, which a robot can outrun.
  await expect(page.locator('#ear')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.locator('#start')).toBeEnabled();
  for (const id of ['profile', 'keyboard', 'look', 'demo', 'start']) {
    await page.focus(`#${id}`);
    await page.keyboard.press('Enter');
    await expect(page.locator('dialog[open]')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    await expect.poll(() => focused(page), id).toBe(id);
  }
});

test('a button that goes or is switched off leaves the focus beside it', async ({ user: { page } }) => {
  const press = async (selector: string) => { await page.focus(selector); await page.keyboard.press('Enter'); };
  await page.click('.cap[data-key="CapsLock"]');
  await page.click('[data-kind="swap"]');
  await page.click('[data-out="Escape"]');
  // The only change: nothing is left to undo, and then nothing to redo.
  await press('#undo');
  await expect(page.locator('#undo')).toBeDisabled();
  await expect.poll(() => focused(page)).toBe('redo');
  await page.keyboard.press('Enter');
  await expect(page.locator('#redo')).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => document.activeElement?.closest('.bar') !== null)).toBe(true);
  // Applying switches its button off, and then the question has the focus.
  await press('#apply');
  await expect.poll(() => focused(page)).toBe('keep');
  await page.keyboard.press('Enter');
  await expect.poll(() => focused(page)).toBe('running');
  // The dialog goes, and the button that opened it is switched off.
  await press('#start');
  await page.focus('#start-apply');
  await page.keyboard.press('Enter');
  await expect(page.locator('#start')).toBeDisabled();
  await expect.poll(() => page.evaluate(() => document.activeElement?.closest('.bar') !== null)).toBe(true);
  // Who uses a mouse gets no focus that nobody asked for.
  await page.click('#undo');
  await page.click('#redo');
  await page.waitForTimeout(100);
  expect(await focused(page)).toBe('BODY');
});
