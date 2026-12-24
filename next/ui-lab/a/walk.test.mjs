// Drives the whole flow with real key events.
// Usage: SHOTS=dir node walk.test.mjs http://127.0.0.1:8931/a/
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { chromium } from '../../../keyrx_ui/node_modules/playwright/index.mjs';

const url = process.argv[2] ?? 'http://127.0.0.1:8931/a/';
const shots = process.env.SHOTS;
if (shots) mkdirSync(shots, { recursive: true });
const browser = await chromium.launch({ executablePath: '/usr/bin/google-chrome', headless: true });
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

async function walk(width, height, scheme) {
  const page = await browser.newPage({ viewport: { width, height }, colorScheme: scheme });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  let actions = 0;
  const shot = async (step) => shots && page.screenshot({ path: `${shots}/${width}x${height}-${scheme}-${step}.png` });
  const press = async (code, hold = 40) => { actions += 1; await page.keyboard.down(code); await sleep(hold); await page.keyboard.up(code); await sleep(30); };
  const click = async (selector) => { actions += 1; await page.click(selector); };
  const focused = () => page.evaluate(() => document.activeElement.id);
  /** What the computer got, oldest first: [key, sent]. */
  const sent = () => page.$$eval('#rows > li[data-key]', (rows) => rows.map((r) => [r.dataset.key, r.dataset.sent]).reverse());
  const forget = () => page.click('#forget');
  const typeIn = () => page.click('#trypad');
  const text = (selector) => page.textContent(selector);

  await page.goto(url);
  await page.waitForSelector('body[data-ready]');
  await shot('0-open');

  // 1: CapsLock -> Esc
  await press('CapsLock');
  await shot('1-selected');
  await press('Escape');
  assert.equal(await focused(), 'trypad', 'after choosing, typing is tried at once');
  const oneKey = actions;
  await press('CapsLock');
  assert.deepEqual(await sent(), [['CapsLock', 'Escape']]);
  await shot('2-caps-esc');

  // 2: Space tap = space, hold = layer with H = Left
  await forget();
  actions = 0;
  await click('#ear');
  await press('Space');
  await click('[data-tab="hold"]');
  await shot('3-taphold');
  await click('[data-hold="layer"]');
  await shot('4-layer-empty');
  await press('KeyH');
  await press('ArrowLeft');
  const tapHold = actions;
  await shot('5-layer-set');
  await press('Space', 60);
  await page.keyboard.down('Space'); await sleep(40);
  await press('KeyH');
  await page.keyboard.up('Space'); await sleep(30);
  await press('KeyH');
  assert.deepEqual(await sent(), [['Space', 'Space'], ['Space', ''], ['KeyH'.slice(3), 'Left'], ['H', 'H']]);
  assert.match(await text('#rows'), /押し続けた扱い/);
  assert.doesNotMatch(await text('body'), /MD_|nav|CapsLock がまだ undefined/);
  await shot('6-typed');

  // 3: why
  await click('#rows > li[data-key="H"]:nth-child(2) > button');
  assert.ok(await page.$('.trace li'), 'steps are shown');
  assert.equal(await page.getAttribute('.cap.lit', 'data-key'), 'H');
  await shot('7-why');

  // tap-hold time: live bar, then a suggestion for a near miss
  await click('[data-view="base"]');
  await click('.cap[data-key="Space"]');
  await forget();
  await typeIn();
  await page.keyboard.down('Space'); await sleep(120);
  assert.match(await text('#held'), /押しています/);
  await shot('8-pending');
  await page.keyboard.up('Space');
  await forget(); await typeIn();
  await page.keyboard.down('Space'); await sleep(235); await page.keyboard.up('Space'); await sleep(60);
  assert.match(await text('#suggest'), /ミリ秒にする/);
  await shot('9-suggest');
  await click('#suggest button');
  assert.deepEqual(await sent(), [['Space', 'Space']], 'the same typing is now a tap');

  // shortcut by pressing it, then the list in words
  await click('.cap[data-key="Semicolon"]');
  await click('[data-tab="shortcut"]');
  await page.keyboard.down('ControlLeft'); await press('KeyC'); await page.keyboard.up('ControlLeft');
  await forget(); await typeIn();
  await press('Semicolon');
  assert.deepEqual(await sent(), [['Semicolon', 'LCtrl C']]);
  await click('#review');
  assert.equal(await page.locator('#list li').count(), 4);
  await shot('10-review');
  await click('#apply');
  assert.match(await text('#bar-note'), /見本/);

  // 4: undo everything, then keys behave as before
  await click('#reset');
  assert.equal(await page.locator('.cap.changed').count(), 0);
  await click('#undo');
  assert.ok(await page.locator('.cap.changed').count() > 0, 'reset can be undone');
  while (!(await page.isDisabled('#undo'))) await click('#undo');
  assert.equal(await page.locator('.cap.changed').count(), 0);
  await forget(); await typeIn();
  await press('CapsLock'); await press('Space'); await press('KeyH');
  assert.deepEqual(await sent(), [['CapsLock', 'CapsLock'], ['Space', 'Space'], ['H', 'H']]);
  await shot('11-undone');

  // keyboard only: Tab moves on outside the listening boxes; Esc held leaves
  await page.focus('#review + #undo, #forget');
  await page.keyboard.press('Shift+Tab');
  assert.notEqual(await focused(), 'forget');
  await typeIn();
  await page.keyboard.down('Escape'); await sleep(1700); await page.keyboard.up('Escape');
  assert.notEqual(await focused(), 'trypad');
  await page.focus('.cap[data-key="A"]');
  await page.keyboard.press('Enter');
  assert.equal(await page.evaluate(() => document.activeElement.dataset.tab), 'swap', 'Enter selects and moves to the panel');
  await page.keyboard.press('Tab');
  assert.equal(await page.evaluate(() => document.activeElement.dataset.tab), 'hold');

  await page.click('[data-layout="us"]');
  assert.equal(await page.locator('.cap[data-key="Muhenkan"]').count(), 0);
  await shot('12-us');
  const overflow = await page.evaluate(() => [document.documentElement.scrollWidth - innerWidth, document.documentElement.scrollHeight - innerHeight]);
  assert.deepEqual(overflow, [0, 0], 'the screen does not scroll');
  assert.deepEqual(errors, []);
  await page.close();
  console.log(`ok ${width}x${height} ${scheme}: one key ${oneKey} actions, tap-hold + layer ${tapHold} actions`);
}

try {
  for (const [width, height] of [[1440, 900], [1280, 800]]) {
    for (const scheme of ['light', 'dark']) await walk(width, height, scheme);
  }
} catch (error) {
  console.error(error);
  process.exitCode = 1;
} finally {
  await browser.close();
}
