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

/** Space tap = Space, hold = its own set of keys with H = Left, from a fresh page. */
async function layerSetup(t) {
  await t.page.reload();
  await t.page.waitForSelector('body[data-ready]');
  await t.press('Space');
  await t.click('[data-tab="hold"]');
  await t.click('[data-hold="layer"]');
  await t.press('KeyH');
  await t.press('ArrowLeft');
  await t.click('[data-view="base"]');
  await t.click('.cap[data-key="Space"]');
}

/** Space down, H down, Space up before the limit, H up. Retries if too slow. */
async function quickRoll(t, heldMs = 150) {
  const { page } = t;
  for (let i = 0; i < 5; i += 1) {
    await t.typeIn();
    const before = (await t.sent()).length;
    await page.keyboard.down('Space'); await sleep(50);
    await page.keyboard.down('KeyH'); await sleep(heldMs - 50);
    await page.keyboard.up('Space'); await page.keyboard.up('KeyH'); await sleep(60);
    const rows = await t.sent();
    if (rows[before][1] === 'Space') return rows.slice(before);
  }
  throw new Error('the machine is too slow for a quick roll');
}

/** Space alone, released just after a limit of 200 ms. */
async function justTooLong(t) {
  for (let i = 0; i < 5 && !(await t.text('#suggest')).includes('ミリ秒にする'); i += 1) {
    await t.forget(); await t.typeIn();
    await t.page.keyboard.down('Space'); await sleep(215); await t.page.keyboard.up('Space'); await sleep(60);
  }
}

async function newestIsVisible(t) {
  return t.page.evaluate(() => {
    const box = document.getElementById('rows').getBoundingClientRect();
    const last = document.querySelector('#rows > li:last-child').getBoundingClientRect();
    return last.top >= box.top - 1 && last.bottom <= box.bottom + 1;
  });
}

async function quickRollJob(t) {
  const { page, shot, click, sent, text } = t;
  await layerSetup(t);
  assert.deepEqual(await quickRoll(t), [['Space', 'Space'], ['H', 'H']], 'rows are in the order the computer got them');
  assert.match(await text('#suggest'), /ミリ秒より長く押すと、Space は出なくなります/);
  const why = await text('#rows > li:last-child');
  assert.match(why, /まだ「押し続けた」と決まっていなかった/);
  assert.doesNotMatch(why, /押していなかった/, 'Space was down');
  await shot('13-roll-offer');
  await click('#suggest button');
  assert.deepEqual((await sent()).slice(-2), [['Space', 'Space'], ['H', 'H']], 'history is kept');
  assert.match(await text('#rows > li:last-child .then'), /いまの設定なら ←/);
  assert.ok(await page.$('#rows > li:nth-last-child(2) .then'), 'Space differs too');
  // Times in the steps count from the first key of the try.
  await click('#rows > li:last-child > button');
  assert.ok(Number((await text('.trace time')).slice(1)) >= 40, 'H starts after Space did');
  for (const code of ['KeyA', 'KeyS', 'KeyD', 'KeyF']) { await t.typeIn(); await t.press(code); }
  await click('#rows > li[data-key="Space"] >> nth=-1 >> button');
  assert.ok(await page.$('#rows .trace'), 'an older row is open');
  assert.ok(await newestIsVisible(t), 'the newest row stays in sight with steps open');
  await shot('14-why-open');
}

async function blockedOfferJob(t) {
  const { shot, click, page, text } = t;
  await layerSetup(t);
  await justTooLong(t);
  await click('#suggest button');
  // Near the new, longer limit, so that lowering it is on the table.
  await quickRoll(t, Number(await page.inputValue('#after')) - 45);
  assert.match(await text('#suggest'), /前に直した「軽く押した」.*H を離すまで Space を押し続けて/);
  assert.equal(await page.locator('#suggest button').count(), 0);
  await shot('15-offer-blocked');
}

async function restoreWordsJob(t) {
  const { page, shot, click, press, text } = t;
  await layerSetup(t);
  await click('.cap[data-key="CapsLock"]');
  await press('Escape');
  await page.locator('[data-view]').nth(1).click();
  assert.match(await text('.cap[data-key="CapsLock"]'), /Esc/, 'a key keeps its usual rule while Space is held');
  await click('[data-view="base"]');
  await click('#review'); await click('#apply');
  await click('.cap[data-key="Space"]');
  await click('[data-tab="revert"]');
  await click('#review');
  assert.match(await text('#list'), /Space を押している間の割り当て: H → 元に戻す/);
  await shot('16-restore-list');
  await click('#review');
  while (!(await page.isDisabled('#undo'))) await click('#undo');
  await click('#review');
  assert.doesNotMatch(await text('body'), /undefined|配列/);
}

/** A page and the few verbs the jobs below use, counting real actions. */
async function open(width, height, scheme) {
  const page = await browser.newPage({ viewport: { width, height }, colorScheme: scheme });
  let actions = 0;
  const t = {
    page,
    errors: [],
    actions: () => actions,
    restart: () => { actions = 0; },
    shot: async (step) => shots && page.screenshot({ path: `${shots}/${width}x${height}-${scheme}-${step}.png` }),
    press: async (code, hold = 40) => { actions += 1; await page.keyboard.down(code); await sleep(hold); await page.keyboard.up(code); await sleep(30); },
    click: async (selector) => { actions += 1; await page.click(selector); },
    focused: () => page.evaluate(() => document.activeElement.id),
    /** What the computer got, oldest first: [key, sent]. */
    sent: () => page.$$eval('#rows > li[data-key]', (rows) => rows.map((r) => [r.dataset.key, r.dataset.sent])),
    forget: () => page.click('#forget'),
    typeIn: () => page.click('#trypad'),
    text: (selector) => page.textContent(selector),
  };
  page.on('pageerror', (e) => t.errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && t.errors.push(m.text()));
  await page.goto(url);
  await page.waitForSelector('body[data-ready]');
  return t;
}

async function oneKeyJob(t) {
  const { page, shot, press, focused, sent, text } = t;
  // 1: CapsLock -> Esc
  await press('CapsLock');
  await shot('1-selected');
  await press('Escape');
  assert.equal(await focused(), 'trypad', 'after choosing, typing is tried at once');
  t.oneKey = t.actions();
  await press('CapsLock');
  assert.deepEqual(await sent(), [['CapsLock', 'Escape']]);
  await shot('2-caps-esc');

  await page.click('#ear');
  assert.match(await text('#inspector'), /キーを1つ選ぶ/, 'choosing again starts from no key');
}

async function tapHoldJob(t) {
  const { page, shot, press, click, sent, text } = t;
  // 2: Space tap = space, hold = layer with H = Left (counted from page open)
  await page.reload();
  await page.waitForSelector('body[data-ready]');
  t.restart();
  await press('Space');
  await click('[data-tab="hold"]');
  await shot('3-taphold');
  await click('[data-hold="layer"]');
  await shot('4-layer-empty');
  await press('KeyH');
  await press('ArrowLeft');
  t.tapHold = t.actions();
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
}

async function whyAndTimingJob(t) {
  const { page, shot, click, sent, forget, typeIn, text } = t;
  // 3: why
  await click('#rows > li[data-sent="Left"] > button');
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
  // Just over the limit. A loaded machine can stretch the hold past the margin
  // (80 ms) in which a suggestion is due, so try a few times.
  for (let i = 0; i < 5 && !(await text('#suggest')).includes('ミリ秒にする'); i += 1) {
    await forget(); await typeIn();
    await page.keyboard.down('Space'); await sleep(215); await page.keyboard.up('Space'); await sleep(60);
  }
  assert.match(await text('#suggest'), /ミリ秒にする/, `rows: ${await text('#rows')}`);
  await shot('9-suggest');
  await click('#suggest button');
  assert.deepEqual(await sent(), [['Space', '']], 'the past row keeps what really arrived');
  assert.match(await text('#rows .then'), /いまの設定なら Space/);
}

async function shortcutAndApplyJob(t) {
  const { page, shot, press, click, sent, forget, typeIn, text } = t;
  // shortcut by pressing it, then the list in words
  await click('.cap[data-key="Semicolon"]');
  await click('[data-tab="shortcut"]');
  await page.keyboard.down('ControlLeft'); await press('KeyC'); await page.keyboard.up('ControlLeft');
  await forget(); await typeIn();
  await press('Semicolon');
  assert.deepEqual(await sent(), [['Semicolon', 'LCtrl C']]);
  await click('#review');
  assert.equal(await page.locator('#list li').count(), 3);
  await shot('10-review');
  await click('#apply');
  assert.match(await text('#bar-note'), /見本/);
}

async function undoJob(t) {
  const { page, shot, press, click, sent, forget, typeIn, text } = t;
  // 4: undo everything, then keys behave as before
  const before = await sent();
  await click('#reset');
  assert.equal(await page.locator('.cap.changed').count(), 0);
  assert.match(await text('#bar-note'), /あと1回『反映する』/);
  assert.deepEqual(await sent(), before, 'restoring does not rewrite what arrived');
  await click('#review');
  assert.match(await text('#review'), /変更はありません/, 'one click confirms the restore');
  await click('#undo');
  assert.ok(await page.locator('.cap.changed').count() > 0, 'reset can be undone');
  while (!(await page.isDisabled('#undo'))) await click('#undo');
  assert.equal(await page.locator('.cap.changed').count(), 0);
  await forget(); await typeIn();
  await press('CapsLock'); await press('Space'); await press('KeyH');
  assert.deepEqual(await sent(), [['CapsLock', 'CapsLock'], ['Space', 'Space'], ['H', 'H']]);
  await shot('11-undone');
}

async function keyboardOnlyJob(t) {
  const { page, shot, focused, typeIn } = t;
  // keyboard only: Tab moves on outside the listening boxes; Esc held leaves
  await page.focus('#forget');
  for (let i = 0; i < 40 && (await focused()) !== 'trypad'; i += 1) await page.keyboard.press('Shift+Tab');
  assert.equal(await focused(), 'trypad', 'Shift+Tab reaches the try box');
  await page.keyboard.press('Tab');
  assert.notEqual(await focused(), 'trypad', 'and walks past it: not armed, no trap');
  await page.focus('#ear');
  await page.click('#ear');
  await page.keyboard.down('Escape'); await sleep(1700); await page.keyboard.up('Escape');
  assert.notEqual(await focused(), 'ear', 'holding Esc leaves the choose box');
  await typeIn();
  await page.keyboard.down('Escape'); await sleep(1700); await page.keyboard.up('Escape');
  assert.notEqual(await focused(), 'trypad');
  await page.focus('.cap[data-key="A"]');
  await page.keyboard.press('Enter');
  assert.equal(await page.evaluate(() => document.activeElement.dataset.tab), 'swap', 'Enter selects and moves to the panel');
  await page.keyboard.press('Tab');
  assert.equal(await page.evaluate(() => document.activeElement.dataset.tab), 'hold');

  const [popup] = await Promise.all([page.waitForEvent('popup'), page.click('text=くわしい説明の画面')]);
  await popup.waitForFunction(() => document.getElementById('config')?.value);
  assert.equal(await popup.inputValue('#config'), (await page.evaluate(() => window.keyrxSession())).config, 'the explanation shows this session');
  await popup.close();

  await page.click('[data-layout="us"]');
  assert.equal(await page.locator('.cap[data-key="Muhenkan"]').count(), 0);
  await shot('12-us');
  const overflow = await page.evaluate(() => [document.documentElement.scrollWidth - innerWidth, document.documentElement.scrollHeight - innerHeight]);
  assert.deepEqual(overflow, [0, 0], 'the screen does not scroll');
}

async function walk(width, height, scheme) {
  const t = await open(width, height, scheme);
  await t.shot('0-open');
  for (const job of [oneKeyJob, tapHoldJob, whyAndTimingJob, shortcutAndApplyJob, undoJob, keyboardOnlyJob, quickRollJob, blockedOfferJob, restoreWordsJob]) await job(t);
  assert.deepEqual(t.errors, []);
  await t.page.close();
  console.log(`ok ${width}x${height} ${scheme}: one key ${t.oneKey} actions, tap-hold + layer ${t.tapHold} actions`);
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
