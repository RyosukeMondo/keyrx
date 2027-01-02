// Drives concept B with real key events.
// usage: SHOTS=dir node walk.test.mjs http://127.0.0.1:8931/b/
import { mkdirSync } from 'node:fs';
import assert from 'node:assert/strict';
import { chromium } from '../../../keyrx_ui/node_modules/playwright/index.mjs';

const url = process.argv[2] ?? 'http://127.0.0.1:8931/b/';
const shots = process.env.SHOTS;
if (shots) mkdirSync(shots, { recursive: true });
const browser = await chromium.launch({ executablePath: '/usr/bin/google-chrome', headless: true });

async function walk(width, height, scheme) {
  const page = await browser.newPage({ viewport: { width, height }, colorScheme: scheme });
  // The engine samples performance.now() in the page. A Node sleep also
  // includes transport and rendering time, enough to cross a tap/hold boundary.
  await page.clock.install({ time: 0 });
  await page.clock.pauseAt(10_000);
  const advance = (ms) => page.clock.runFor(ms);
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  let actions = 0;
  const press = async (key, hold = 30) => { actions++; await page.keyboard.down(key); await advance(hold); await page.keyboard.up(key); };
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
  const warns = () => page.evaluate(() => !window.dispatchEvent(new Event('beforeunload', { cancelable: true })));
  assert.equal(await warns(), false, 'nothing to lose yet');
  await shot('01-open');

  // 1. CapsLock -> Esc
  await press('CapsLock');
  assert.equal(await armed(), 'slot-out');
  await press('Escape');
  assert.equal(await armed(), 'try');
  assert.match(await text('#try-title'), /まだ反映していない変更も使います/);
  const oneKey = actions;
  await press('CapsLock');
  assert.equal(await sent(), 'Escape');
  assert.match(await text('#reason'), /Caps ?文のとおり: Caps は Esc/);
  await shot('02-caps-esc');
  assert.equal(await warns(), true, 'unapplied change');

  // The explanation screen opens beside this one and reads this session.
  const [popup] = await Promise.all([page.waitForEvent('popup'), page.click('text=くわしい説明の画面')]);
  const session = await popup.evaluate(() => window.opener.keyrxSession());
  assert.match(session.config, /CapsLock = "Escape"/);
  assert.match(session.recording, /"CapsLock"/);
  await popup.close();
  assert.equal(await sent(), 'Escape', 'still here');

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

  // The latest try only: nothing old stays beside a press that sends nothing.
  await press('KeyA');
  await page.keyboard.down('Space');
  await advance(50);
  assert.equal(await text('#got'), 'まだ待っています');
  await advance(300);
  assert.equal(await text('#got'), '空白 は押している間の切り替えだけで、文字は出ません');
  await page.keyboard.up('Space');
  assert.equal(await sent(), '');
  assert.match(await text('#log .row >> nth=0'), /空白 は押している間の切り替えだけ/);
  await press('KeyA');
  await press('KeyB');
  assert.equal(await sent(), 'B');

  await fresh();
  await press('Space', 60);
  assert.equal(await sent(), 'Space', 'Space alone is a space');

  await fresh();
  await page.keyboard.down('Space');
  await advance(80);
  assert.equal(await page.isVisible('#pending'), true, 'pending bar');
  await shot('03-pending');
  await advance(220);
  await press('KeyH');
  await page.keyboard.up('Space');
  assert.equal(await sent(), 'Left', 'Space + H is Left');

  await fresh();
  await press('KeyH');
  assert.equal(await sent(), 'H', 'H alone is H');
  assert.match(await text('#reason'), /H の文は「空白 を押している間」だけのものなので、そのまま送りました。$/);

  // Misfire: held a little too long, the offer is verified and works.
  await fresh();
  await press('Space', 230);
  assert.match(await text('#offer'), /200 → \d+ ミリ秒.*軽く押した/);
  await shot('04-offer');
  const took = (await text('#offer')).match(/時間 (\d+)ミリ秒/)[1];
  await click('#log .row >> nth=0');
  assert.match(await text('#log .detail'), new RegExp(`${took}ms離された`), 'same press, same ms');
  await click('#log .row >> nth=0');
  assert.match(await text('#offer'), /押し続けた扱いになるまで、\d+ミリ秒待つようになります/);
  await click('#accept-offer');
  assert.equal(await armed(), 'try');
  assert.match(await text('#reason'), /押し続けた扱い/);
  assert.match(await text('#offer'), /もう一度、同じように打ってみてください/);
  await shot('04b-retry');
  await press('Space', 230);
  assert.equal(await sent(), 'Space', 'the offered limit makes it a tap');
  assert.doesNotMatch(await text('#offer'), /もう一度/);

  // Lowering it again would undo that fix: not offered.
  await press('Space', 242);
  assert.match(await text('#offer'), /前に直した 空白（\d+ミリ秒）がまた「押し続けた」.*変えないほうがよい/);
  assert.equal(await page.locator('#accept-offer').count(), 0);
  await shot('04c-no-pingpong');

  // Two misfires in a row: still offered, saying what else changes.
  await click('#undo');
  await fresh();
  await press('Space', 230);
  await press('Space', 230);
  assert.match(await text('#offer'), /前に打った 空白 1回も「軽く押した」に変わります/);
  await shot('04d-twice');
  await click('#accept-offer');

  // Space+H before the misfire: only the tap-hold presses are counted.
  const chord = async (hAt, spaceUp, hUp) => {
    await page.keyboard.down('Space');
    await advance(hAt);
    await page.keyboard.down('KeyH');
    await advance(spaceUp - hAt);
    await page.keyboard.up('Space');
    await advance(hUp - spaceUp);
    await page.keyboard.up('KeyH');
  };
  const clearOfBar = () => page.evaluate(() => document.querySelector('#offer > *').getBoundingClientRect().bottom <= document.getElementById('changes').getBoundingClientRect().top);
  const setLimit = async (ms) => {
    await page.fill('#after', String(ms));
    await page.press('#after', 'Tab');
    await advance(1); // limit() defers rendering until focus has moved.
    await page.waitForSelector('.all li[data-rule="base:Space"] >> text=' + ms + 'ミリ秒');
  };
  await setLimit(200);
  await fresh();
  await chord(215, 225, 240);
  await press('Space', 230);
  const counted = await text('#offer');
  assert.match(counted, /前に打った 空白 1回も「軽く押した」/);
  assert.doesNotMatch(counted, /undefined|打った H/);
  assert.equal(await clearOfBar(), true, 'advice is above the bottom bar');

  // A tap earns advice only within 40 ms of the 200 ms limit.
  await fresh();
  await chord(90, 159, 200);
  assert.match(await text('#reason'), /159 ミリ秒で離しました/);
  assert.equal(await text('#offer'), '');

  // A quick Space+H, then a long Space: the two wishes conflict, and it says so.
  await fresh();
  await chord(90, 160, 200);
  assert.match(await text('#reason'), /160 ミリ秒で離しました/);
  assert.match(await text('#reason'), /押した時に 空白 も押されていましたが/);
  assert.match(await text('#offer'), /200 → 140 ミリ秒/);
  assert.match(await text('#offer'), /空白 を140ミリ秒より長く押すと、空白は出なくなります/);
  await click('#accept-offer');
  await press('Space', 230);
  assert.match(await text('#offer'), /前に直した 空白（1\d\dミリ秒）がまた「軽く押した」.*両立できない/);
  assert.equal(await page.locator('#accept-offer').count(), 0);
  assert.equal(await clearOfBar(), true);
  await shot('04e-conflict');

  // 3. Why
  await fresh();
  await page.keyboard.down('Space');
  await advance(330);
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
  await setLimit(300);
  // Back to the beginning; the tried keys stay, marked as old results.
  const rows = () => page.locator('#log .row').count();
  const tried = await rows();
  assert.ok(tried > 0);
  await click('#revert');
  assert.equal(await text('#apply'), 'まだ何も変えていません');
  assert.equal(await page.isDisabled('#apply'), true);
  assert.equal(await armed(), 'find', 'the half-made sentence is closed');
  assert.equal(await warns(), false);
  assert.equal(await rows(), tried, 'the log is kept');
  assert.match(await text('#log .row >> nth=0'), /前の設定での結果/);
  await page.locator('.why').scrollIntoViewIfNeeded();
  await shot('07b-old-rows');
  await page.evaluate(() => scrollTo(0, 0));
  await fresh();
  await press('CapsLock');
  await press('KeyH');
  assert.equal(await sent(), 'H');
  assert.doesNotMatch(await text('#log'), /前の設定/);
  await shot('08-reverted');

  // The same key into the blank changes nothing and says so.
  await click('#find');
  await press('KeyQ');
  await press('KeyQ');
  assert.equal(await armed(), 'slot-out');
  assert.match(await text('#sentence'), /同じキーなので、何も変わりません/);
  await shot('09-same-key');
  await press('KeyW');
  assert.doesNotMatch(await text('#sentence'), /同じキー/);

  // Applied, the bar stays; "all back" also takes back what was applied.
  await click('#apply');
  assert.equal(await page.isVisible('#changes'), true);
  assert.equal(await text('#apply'), '変更はありません');
  assert.equal(await page.isDisabled('#undo'), false);
  assert.equal(await page.isDisabled('#revert'), false);
  await shot('10-applied');
  await click('#revert');
  assert.match(await text('#apply'), /変更 1件（全部元に戻す）/);
  assert.equal(await page.locator('.all li[data-rule]').count(), 0);
  await shot('11-all-back');
  await click('#apply');
  assert.equal(await text('#apply'), 'まだ何も変えていません');
  // Undo still works after applying: the sentence comes back as a change.
  await click('#undo');
  assert.equal(await count(), 1);

  // Taking back one removed layer sentence brings its holding key with it.
  await click('#find');
  await press('Space');
  await click('#add-hold');
  await click('#choose-layer');
  await press('KeyH');
  await press('ArrowLeft');
  await click('#apply');
  await click('#revert');
  await click('#changes li >> text=/空白 を押している間.*/ >> .. >> text=取り消す');
  assert.equal(await page.locator('.all li[data-rule="hold_Space:H"]').count(), 1);
  assert.equal(await page.locator('.all li[data-rule="base:Space"]').count(), 1);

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
