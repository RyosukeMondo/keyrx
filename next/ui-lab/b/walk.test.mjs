// Drives concept B with real key events.
// usage: SHOTS=dir node walk.test.mjs http://127.0.0.1:8931/b/
import { mkdirSync } from 'node:fs';
import assert from 'node:assert/strict';
import { chromium } from '../../../keyrx_ui/node_modules/playwright/index.mjs';

const url = process.argv[2] ?? 'http://127.0.0.1:8931/b/';
const shots = process.env.SHOTS;
if (shots) mkdirSync(shots, { recursive: true });
const browser = await chromium.launch({ executablePath: '/usr/bin/google-chrome', headless: true });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function walk(width, height, scheme) {
  const page = await browser.newPage({ viewport: { width, height }, colorScheme: scheme });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  let actions = 0;
  const press = async (key, hold = 30) => { actions++; await page.keyboard.down(key); await sleep(hold); await page.keyboard.up(key); };
  const click = async (selector) => { actions++; await page.click(selector); };
  const armed = () => page.evaluate(() => document.activeElement?.dataset.armed === 'true' && document.activeElement.id);
  const sent = () => page.getAttribute('#got', 'data-sent');
  const text = (selector) => page.textContent(selector);
  const shot = async (name) => shots && page.screenshot({ path: `${shots}/${name}-${width}x${height}-${scheme}.png` });
  // Each trial starts from an empty "got" line.
  const fresh = async () => { await page.click('#forget'); await page.click('#try'); };

  await page.goto(url);
  await page.waitForSelector('body[data-ready]');
  assert.equal(await armed(), 'find');
  await shot('01-open');

  // 1. CapsLock -> Esc
  await press('CapsLock');
  assert.equal(await armed(), 'slot-out');
  await press('Escape');
  assert.equal(await armed(), 'try');
  const oneKey = actions;
  await press('CapsLock');
  assert.equal(await sent(), 'Escape');
  assert.match(await text('#reason'), /Caps ?文のとおり: Caps は Esc/);
  await shot('02-caps-esc');

  // 2. Space: tap = space, hold = layer with H = Left
  await click('#find');
  await press('Space');
  await click('#add-hold');
  assert.equal(await armed(), 'slot-hold');
  await click('#choose-layer');
  assert.equal(await armed(), 'layer-from');
  await press('KeyH');
  assert.equal(await armed(), 'layer-to');
  await press('ArrowLeft');
  assert.equal(await armed(), 'try');
  const tapHold = actions - oneKey - 1;

  await fresh();
  await press('Space', 60);
  assert.equal(await sent(), 'Space', 'Space alone is a space');

  await fresh();
  await page.keyboard.down('Space');
  await sleep(80);
  assert.equal(await page.isVisible('#pending'), true, 'pending bar');
  await shot('03-pending');
  await sleep(220);
  await press('KeyH');
  await page.keyboard.up('Space');
  assert.equal(await sent(), 'Left', 'Space + H is Left');

  await fresh();
  await press('KeyH');
  assert.equal(await sent(), 'H', 'H alone is H');

  // Misfire: held a little too long, the offer is verified and works.
  await fresh();
  await press('Space', 230);
  assert.match(await text('#offer'), /200 → \d+ ミリ秒.*軽く押した/);
  await shot('04-offer');
  await click('#accept-offer');
  await fresh();
  await press('Space', 230);
  assert.equal(await sent(), 'Space', 'the offered limit makes it a tap');

  // 3. Why
  await fresh();
  await page.keyboard.down('Space');
  await sleep(330);
  await press('KeyH');
  await page.keyboard.up('Space');
  await click('#log .row >> nth=0');
  assert.match(await text('#log .detail'), /使った文: H は ←/);
  assert.equal(await page.locator('.all li.marked[data-rule="hold_Space:H"]').count(), 1);
  const shown = await page.textContent('body');
  assert.doesNotMatch(shown, /MD_|hold_Space|行目|undefined/);
  await shot('05-why');
  await page.locator('.why').scrollIntoViewIfNeeded();
  await shot('05b-why-scrolled');
  await page.evaluate(() => scrollTo(0, 0));

  // Search by key, a shortcut as output, the list dialog.
  await click('#find-rule');
  await press('KeyH');
  assert.equal(await page.locator('.all li[data-rule]').count(), 1);
  await click('.all >> text=すべて表示');
  await click('#find');
  await press('F1');
  await page.keyboard.down('ControlLeft');
  await press('KeyC');
  await page.keyboard.up('ControlLeft');
  await fresh();
  await press('F1');
  assert.equal(await sent(), 'LCtrl+C');
  await click('#find');
  await press('KeyQ');
  await click('.from-list');
  await shot('06-picker');
  await page.keyboard.press('Escape');

  // Tab never traps: an unarmed listener lets Tab pass, Shift+Tab leaves.
  await page.click('#try');
  await page.keyboard.press('Shift+Tab');
  assert.equal(await armed(), false);
  await page.focus('#find');
  await page.keyboard.press('Tab');
  assert.notEqual(await page.evaluate(() => document.activeElement.id), 'find');
  await shot('07-changes');

  // 4. Undo: one step, then everything.
  const count = async () => Number((await text('#apply')).match(/\d+/)[0]);
  const before = await count();
  assert.equal(before, 4);
  await click('#undo');
  assert.equal(await count(), before - 1);
  await click('#changes li >> nth=0 >> text=取り消す');
  assert.equal(await count(), before - 2);
  await click('#undo');
  assert.equal(await count(), before - 1);
  // Editing the limit and tabbing on must not break the page.
  await page.click('.all li[data-rule="base:Space"] .line');
  await page.fill('#after', '300');
  await page.press('#after', 'Tab');
  await page.waitForSelector('.all li[data-rule="base:Space"] >> text=300ミリ秒');
  await click('#revert');
  assert.equal(await count(), 0);
  await fresh();
  await press('CapsLock');
  await press('KeyH');
  assert.equal(await sent(), 'CapsLock H');
  await shot('08-reverted');

  await page.click('[data-layout="us"]');
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  assert.ok(overflow <= 0, `horizontal overflow ${overflow}px`);
  assert.deepEqual(errors, []);
  await page.close();
  return { oneKey, tapHold };
}

try {
  for (const [w, h] of [[1440, 900], [1280, 800]]) {
    for (const scheme of ['light', 'dark']) {
      const counts = await walk(w, h, scheme);
      console.log(`ok ${w}x${h} ${scheme}: 1-key change ${counts.oneKey} actions, tap-hold+layer ${counts.tapHold} actions`);
    }
  }
} catch (error) {
  console.error(error);
  process.exitCode = 1;
} finally {
  await browser.close();
}
