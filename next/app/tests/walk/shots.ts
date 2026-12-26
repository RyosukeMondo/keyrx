// Pictures of the main moments in light and dark at three sizes. For looking
// at, not a test: `node tests/walk/shots.ts [folder]` with the demo served.
import { chromium, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { startRecording } from './recording.ts';
import { openService } from './service/open.ts';

const url = process.env['URL'] ?? 'http://127.0.0.1:8941/';
const folder = process.argv[2] ?? 'shots';
const only = process.argv[3];
mkdirSync(folder, { recursive: true });
const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms));

const SIZES = { small: { width: 900, height: 600 }, middle: { width: 1440, height: 900 }, large: { width: 1920, height: 1200 }, zoomed: { width: 450, height: 300 }, narrow: { width: 480, height: 800 } };

const CAPS = ['.cap[data-key="CapsLock"]', '.chooser [data-out="Escape"]'];
const outside = (page: Page, line: string) => page.evaluate((more) => {
  const lab = window.keyrxDemo?.lab;
  lab?.editOutside('はじめて', `${lab.files.get('はじめて')?.text.trimEnd() ?? ''}\n${more}\n`);
}, line);
async function change(page: Page) { for (const at of CAPS) await page.click(at); }

async function roll(page: Page) {
  await page.locator('#pad').click();
  await page.keyboard.down('Space');
  await sleep(50);
  await page.keyboard.down('KeyH');
  await sleep(90);
  await page.keyboard.up('Space');
  await page.keyboard.up('KeyH');
  await page.keyboard.press('CapsLock');
  await sleep(80);
}

const MOMENTS: Record<string, (page: Page) => Promise<void>> = {
  first: async () => {},
  key: async (page) => {
    await page.keyboard.press('CapsLock');
  },
  hold: async (page) => {
    await page.keyboard.press('Space');
    await page.click('[data-kind="tap_hold"]');
  },
  set: async (page) => {
    await MOMENTS['hold']?.(page);
    await page.click('[data-set="own"]');
    await page.keyboard.press('KeyH');
    await page.keyboard.press('ArrowLeft');
  },
  why: async (page) => {
    await MOMENTS['set']?.(page);
    await page.click('[data-view="usual"]');
    await roll(page);
    await page.locator('#rows > li[data-key="H"] button[aria-expanded]').click();
  },
  changes: async (page) => {
    await MOMENTS['set']?.(page);
    await page.click('#list');
  },
  trial: async (page) => {
    await MOMENTS['set']?.(page);
    await page.click('#apply');
    await sleep(100);
  },
  work: async (page) => {
    await page.click('#profile');
    await page.click('[data-profile="仕事"]');
  },
  many: async (page) => {
    await MOMENTS['work']?.(page);
    await page.click('[data-key="Muhenkan"]');
  },
  script: async (page) => {
    await page.click('#profile');
    await page.click('[data-profile="vim"]');
    await page.click('[data-key="Space"]');
  },
  broken: async (page) => {
    await page.click('#profile');
    await page.click('[data-profile="書きかけ"]');
  },
  together: async (page) => {
    await page.click('#profile');
    await page.click('[data-profile="同時押し"]');
  },
  chord: async (page) => {
    await MOMENTS['together']?.(page);
    await page.click('[data-rule="J+K"]');
  },
  gather: async (page) => {
    await MOMENTS['chord']?.(page);
    await page.click('[data-slot="key"]');
    await page.click('.cap[data-key="L"]');
  },
  time: async (page) => {
    await MOMENTS['chord']?.(page);
    await page.fill('#within input', '90');
    await page.press('#within input', 'Enter');
    await page.click('#list');
  },
  tooLate: async (page) => {
    await MOMENTS['chord']?.(page);
    await page.click('#pad');
    await page.evaluate(() => {
      const store = window.keyrxDemo?.store;
      store?.tryKey('J', true);
      const until = performance.now() + 75;
      while (performance.now() < until);
      for (const [key, down] of [['K', true], ['J', false], ['K', false]] as const) store?.tryKey(key, down);
    });
  },
  one: async (page) => {
    await MOMENTS['together']?.(page);
    await page.click('.cap[data-key="J"]');
  },
  pauses: async (page) => {
    await MOMENTS['together']?.(page);
    await page.click('[data-key="F"]');
    await page.click('[data-slot="pause"]');
  },
  app: async (page) => {
    await MOMENTS['together']?.(page);
    await page.click('[data-view*="code"]');
  },
  worse: async (page) => {
    await MOMENTS['set']?.(page);
    await roll(page);
    await page.click('.offer li:first-child [data-offer]');
    await page.click('#pad');
    await page.keyboard.press('Space', { delay: 160 });
    await sleep(100);
  },
  lapsed: async (page) => {
    await MOMENTS['set']?.(page);
    await page.click('#apply');
    await page.click('#back');
  },
  slip: async (page) => { for (const [ms, key, down] of [[0, 'KeyG', 1], [50, 'KeyG', 0], [60, 'Space', 1], [60, 'KeyH', 1], [50, 'KeyH', 0], [20, 'Space', 0]] as const) { if (ms === 0) { await MOMENTS['set']?.(page); await page.click('[data-view="usual"]'); await page.click('#pad'); } await sleep(ms); if (down) await page.keyboard.down(key); else await page.keyboard.up(key); } },
  record: async (page) => page.click('#record'),
  split: async (page) => {
    for (const [name, key] of [['Desk Keyboard', 'Escape'], ['Travel Keyboard', 'Delete']]) {
      await page.click('#keyboard');
      await page.click(`[data-own="${name}"]`);
      await page.click('.cap[data-key="CapsLock"]');
      await page.click(`.chooser [data-out="${key}"]`);
      await page.keyboard.press('CapsLock');
    }
  },
  rest: async (page) => {
    await MOMENTS['split']?.(page);
    await page.click('#apply');
    await page.click('#keep');
    await page.click('#keyboard');
    await page.click('[data-match="*"]');
  },
  boards: async (page) => { await page.click('#keyboard'); await page.click('[data-own="Desk Keyboard"]'); await page.click('#keyboard'); },
  undone: async (page) => {
    await page.click('.cap[data-key="CapsLock"]');
    await page.click('.chooser [data-out="Escape"]');
    await page.click('#apply');
    await page.waitForSelector('.trial');
    await page.click('#undo');
  },
  late: async (page) => {
    await page.click('#profile');
    await page.click('[data-profile="同時押し"]');
    await page.click('#pad');
    await page.keyboard.down('KeyJ'); await sleep(110); await page.keyboard.down('KeyK'); await sleep(40);
    await page.keyboard.up('KeyJ'); await page.keyboard.up('KeyK');
  },
  oneApp: async (page) => { await page.click('#profile'); await page.click('[data-profile="同時押し"]'); await page.click('[data-view*="code"]'); },
  times: async (page) => { await page.click('.cap[data-key="A"]'); await page.click('[data-kind="tap_hold"]'); await page.click('.chooser [data-out="LCtrl"]'); await page.click('[data-slot="pause"]'); },
  demo: async (page) => page.click('#demo'),
  holdKeys: async (page) => { await page.click('#record'); await page.click('#record-start'); await page.waitForSelector('#hold-keys'); },
  profiles: async (page) => page.click('#profile'),
  keyboards: async (page) => page.click('#keyboard'),
  look: async (page) => page.click('#look'),
  copy: async (page) => {
    await MOMENTS['script']?.(page);
    await page.click('[data-copy-script]');
  },
  editor: async (page) => {
    await MOMENTS['script']?.(page);
    await page.click('[data-open-script]');
  },
  start: async (page) => {
    await MOMENTS['work']?.(page);
    await page.click('#start');
  },
  save: async (page) => {
    await MOMENTS['work']?.(page);
    await page.click('#apply');
    await page.click('#keep');
    await page.click('#record');
    await startRecording(page);
    await page.keyboard.press('KeyF');
    await page.keyboard.press('KeyA');
    await page.click('#save');
  },
  recording: async (page) => {
    await MOMENTS['save']?.(page);
    await page.keyboard.press('Escape');
  },
  saved: async (page) => {
    await MOMENTS['save']?.(page);
    if (await page.locator('dialog input[type="checkbox"]').count()) await page.check('dialog input[type="checkbox"]');
    await Promise.all([page.waitForEvent('download'), page.click('#save-file', { timeout: 3000 })]);
  },
  news: async (page) => { await change(page); await page.click('#apply'); await page.waitForSelector('#keep'); await outside(page, 'B = "C" # by hand'); await page.waitForSelector('#news'); },
  below: async (page) => { await page.evaluate(() => window.scrollTo(0, 500)); await change(page); await page.evaluate(() => window.scrollTo(0, 500)); await outside(page, 'B = "C"'); await sleep(200); },
  choice: async (page) => { await change(page); await outside(page, 'CapsLock = "Delete"\nG = "H"'); await page.waitForSelector('#conflicts'); },
  commentsList: async (page) => { await MOMENTS['work']?.(page); await page.click('.cap[data-key="F12"]'); await page.click('#panel [data-kind="printed"]'); await page.click('#list'); },
  switches: async (page) => { await MOMENTS['work']?.(page); await page.click('#start'); },
  beside: async (page) => { await openService(page); await page.evaluate(() => window.keyrxService?.wire.remappers(['PowerToys', 'AutoHotkey'])); await page.click('#anyway'); await page.waitForSelector('#also'); },
  across: async (page) => { await page.click('#record'); await startRecording(page); await page.keyboard.press('KeyF'); await change(page); await page.click('#apply'); await sleep(200); await page.keyboard.press('KeyJ'); await page.waitForSelector('.judged'); await sleep(1200); await page.locator('.judged').last().scrollIntoViewIfNeeded(); },
  besidePaused: async (page) => { await MOMENTS['beside']?.(page); await page.click('#pause'); await page.waitForSelector('#resume'); },
  gone: async (page) => { await openService(page); await change(page); await page.evaluate(() => window.keyrxService?.wire.die()); await page.waitForSelector('[data-notice="offline"]'); },
  oneAppUnknown: async (page) => { await openService(page); await page.evaluate(() => window.keyrxService?.wire.runs('はじめて', 'version = 1\n[[keyboard]]\n[keyboard.keys]\nB = "C"\n[[keyboard.when]]\napp = "code*"\n[keyboard.when.keys]\nA = "Escape"\n[[keyboard.when]]\napp = "!chromium"\n[keyboard.when.keys]\nD = "Escape"\n')); await page.locator('[data-view*="code"]').click(); await sleep(100); },
  english: async (page) => {
    await page.click('#look');
    await page.click('text=English');
    await page.click('text=US)');
    await page.keyboard.press('Escape');
    await page.click('#ear');
    await MOMENTS['why']?.(page);
  },
  englishScript: async (page) => {
    await page.click('#look');
    await page.click('text=English');
    await page.keyboard.press('Escape');
    await MOMENTS['script']?.(page);
  },
};

const browser = await chromium.launch();
for (const [size, viewport] of Object.entries(SIZES)) {
  for (const colorScheme of ['light', 'dark'] as const) {
    for (const [name, moment] of Object.entries(MOMENTS)) {
      const file = `${name}-${size}-${colorScheme}`;
      if (only && !new RegExp(only).test(file)) continue;
      const page = await browser.newPage({ baseURL: url, viewport, colorScheme, locale: 'ja-JP' });
      page.on('pageerror', (e) => console.log(file, 'ERROR', e.message));
      page.on('console', (m) => { if (m.type() === 'error') console.log(file, 'console', m.text()); });
      try {
        await page.goto(url);
        await page.waitForSelector('body[data-ready="yes"]');
        await sleep(60);
        await moment(page);
        await sleep(250);
        const out = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
        if (out > 0) console.log(file, 'wider than the window by', out);
      } catch (e) {
        console.log(file, 'FAILED', String(e).split('\n').slice(0, 3).join(' '));
      }
      await page.screenshot({ path: `${folder}/${file}.png` });
      await page.close();
    }
  }
}
await browser.close();
