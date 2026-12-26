// Whatever the size of the window, from the 480 pixels that the program allows:
// the button that matters in each state can be seen and clicked, and so can all
// others, once it is scrolled there. What is typed and advised is not covered.
import { expect, pace, test } from './page.ts';
import type { Page } from '@playwright/test';
import { startRecording } from './recording.ts';
import { serve } from './service/open.ts';

/** Every ten pixels, and both sides of each width at which something changes. */
const WIDTHS = [...Array.from({ length: 101 }, (_, i) => 480 + i * 10), 759, 761, 859, 861, 1099, 1101, 1239, 1241, 1399, 1401, 1479, 1481];
const HEIGHTS = [480, 600, 800, 1000];

interface Reached {
  /** What one wants to press there. */
  main: string;
  go: (page: Page) => Promise<unknown>;
  /** In front of a pretended service: the demo cannot be in this state. */
  service?: true;
  /** With a clock that can be put forward. */
  clock?: true;
}

const STATES: Record<string, Reached> = {
  'a change': { main: '#apply', go: (page) => change(page) },
  'a trial': { main: '#keep', go: async (page) => { await change(page); await page.click('#apply'); await page.waitForSelector('#keep'); } },
  'a pause': { main: '#resume', go: async (page) => { await change(page); await page.click('#pause'); await page.waitForSelector('#resume'); } },
  'another profile': { main: '#apply', go: async (page) => { await page.click('#profile'); await page.click('[data-profile="仕事"]'); } },
  'a recording': { main: '#stop', go: async (page) => { await page.click('#record'); await startRecording(page); } },
  'advice': { main: '[data-offer]', go: advice },
  'a script': { main: '[data-copy-script]', go: async (page) => { await page.click('#profile'); await page.click('[data-profile="vim"]'); await page.click('.cap[data-key="Space"]'); } },
  'mistakes': { main: '.problems li button', go: async (page) => { await page.click('#profile'); await page.click('[data-profile="書きかけ"]'); } },
  'a question': { main: 'dialog[open] button.main', go: async (page) => { await change(page); await page.click('#start'); } },
  'a file that was saved elsewhere': { main: '#seen', go: async (page) => { await change(page); await outside(page, 'B = "C" # by hand'); await page.waitForSelector('#news'); } },
  'a file that was saved elsewhere in a trial': { main: '#keep', go: async (page) => { await change(page); await page.click('#apply'); await page.waitForSelector('#keep'); await outside(page, 'B = "C"'); await page.waitForSelector('#news'); } },
  'a choice between here and the file': { main: '[data-take="here"]', go: async (page) => { await change(page); await outside(page, 'CapsLock = "Delete"'); await page.waitForSelector('#conflicts'); } },
  'a service that is gone': { main: '#undo', service: true, go: async (page) => { await change(page); await page.evaluate(() => window.keyrxService?.wire.die()); await page.waitForSelector('[data-notice="offline"]'); } },
  'keyrx beside another remapper': { main: '#pause', service: true, go: async (page) => { await page.evaluate(() => window.keyrxService?.wire.remappers(['PowerToys', 'AutoHotkey'])); await page.click('#anyway'); await page.waitForSelector('#also'); } },
  'another program that changes keys': { main: '#anyway', service: true, go: (page) => page.evaluate(() => window.keyrxService?.wire.remappers(['PowerToys', 'AutoHotkey'])) },
  'the recording of another program': { main: '#stop-other', service: true, go: async (page) => {
    // While a field listens nobody can record.
    await page.evaluate(() => (document.activeElement as HTMLElement).blur());
    await expect.poll(() => page.evaluate(() => window.keyrxService?.wire.mode())).toBe('remapping');
    await page.evaluate(() => window.keyrxService?.wire.theirs('/usr/bin/python3 (4711)'));
    await page.waitForSelector('#stop-other');
  } },
  'a recording that soon ends': { main: '#renew', clock: true, go: async (page) => {
    await page.click('#record');
    await startRecording(page);
    await page.clock.fastForward('07:05');
  } },
  'keys to press together': { main: '[data-gathered]', go: async (page) => { await together(page); await page.click('[data-slot="key"]'); await page.click('.cap[data-key="L"]'); } },
  'a rule for keys together': { main: '[data-slot="out"]', go: async (page) => { await together(page); await page.click('[data-slot="out"]'); } },
  'the time for keys together': { main: '#within input', go: async (page) => { await together(page); await page.fill('#within input', '90'); await page.press('#within input', 'Enter'); } },
  'advice for keys together': { main: '[data-offer]', go: async (page) => {
    await together(page);
    await page.click('#pad');
    await pace(page, [['+J', 0], ['+K', 75], ['-J', 30], ['-K', 5]]);
    await page.waitForSelector('[data-offer]');
  } },
};

async function together(page: Page) {
  await page.click('#profile');
  await page.click('[data-profile="同時押し"]');
  await page.click('[data-rule="J+K"]');
}

const outside = (page: Page, line: string) => page.evaluate((more) => {
  const lab = window.keyrxDemo?.lab;
  lab?.editOutside('はじめて', `${lab.files.get('はじめて')?.text.trimEnd() ?? ''}\n${more}\n`);
}, line);

async function change(page: Page) {
  await page.click('.cap[data-key="CapsLock"]');
  await page.click('.chooser [data-out="Escape"]');
}

async function advice(page: Page) {
  await page.keyboard.press('Space');
  await page.click('[data-kind="tap_hold"]');
  await page.click('[data-set="own"]');
  await page.keyboard.press('KeyH');
  await page.keyboard.press('ArrowLeft');
  await page.click('[data-view="usual"]');
  await page.click('#pad');
  await pace(page, [['+Space', 0], ['+H', 50], ['-Space', 105], ['-H', 5]]);
  await page.waitForSelector('[data-offer]');
}

/** What cannot be clicked, with what lies over it. */
const covered = (page: Page, main: string) => page.evaluate((selector) => {
  // It goes as soon as the top is in sight, which this loop does not wait for.
  document.querySelector<HTMLElement>('#above')?.style.setProperty('display', 'none');
  const root = document.querySelector('dialog[open]') ?? document;
  const wanted = document.querySelector(selector);
  const all = [...root.querySelectorAll<HTMLElement>('button:enabled, input, select, #rows > li, .offer dl')].filter((e) => !e.closest('[inert]') && e.checkVisibility());
  const wrong = wanted?.matches(':enabled') ? [] : [`${selector} is not there`];
  if (document.documentElement.scrollWidth > window.innerWidth) wrong.push(`${document.documentElement.scrollWidth} wide`);
  // Else the line at the top could be scrolled away.
  if (window.innerWidth > 860 && window.innerHeight > 480 && document.documentElement.scrollHeight > window.innerHeight) wrong.push(`${document.documentElement.scrollHeight} high`);
  for (const one of all) {
    one.scrollIntoView({ block: 'center', inline: 'center', behavior: 'instant' });
    const { x, y, width, height } = one.getBoundingClientRect();
    const [mx, my] = [x + width / 2, y + height / 2];
    for (const [px, py] of [[mx, my], [x + 5, my], [x + width - 5, my], [mx, y + 5], [mx, y + height - 5]] as const) {
      const hit = document.elementFromPoint(px, py);
      if (hit && (one.contains(hit) || hit.closest('label')?.contains(one))) continue;
      wrong.push(`${one.id || one.className || one.textContent} under ${hit ? hit.id || hit.className || hit.tagName : 'nothing'}`);
      break;
    }
  }
  return wrong;
}, main);

for (const language of ['ja', 'en'] as const) {
  test.describe(language, () => {
    test.use({ locale: language === 'ja' ? 'ja-JP' : 'en-US' });
    for (const [name, { main, go, service, clock }] of Object.entries(STATES)) {
      test(`${name}: what one wants to press is in reach at every width`, async ({ user: { page } }) => {
        test.setTimeout(240_000);
        const wrong: string[] = [];
        if (service) await serve(page);
        if (clock) await page.clock.install();
        for (const height of HEIGHTS) {
          await page.evaluate(() => sessionStorage.clear());
          await page.setViewportSize({ width: 1440, height: 900 });
          await page.goto('about:blank');
          await page.goto(service ? './service/' : './?trial=900');
          await page.waitForSelector('body[data-ready="yes"]');
          await page.waitForSelector('#ear:focus');
          await go(page);
          for (const width of WIDTHS) {
            await page.setViewportSize({ width, height });
            wrong.push(...(await covered(page, main)).map((what) => `${width}x${height}: ${what}`));
          }
        }
        expect(wrong).toEqual([]);
      });
    }
  });
}
