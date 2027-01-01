// Drives the page in a real browser: node walk.test.mjs [base URL]
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const { chromium } = createRequire(new URL('../../../keyrx_ui/package.json', import.meta.url))('playwright');
const base = process.argv[2] ?? 'http://127.0.0.1:8931';
const shots = process.env.SHOTS;

const browser = await chromium.launch({ executablePath: process.env.CHROME ?? '/usr/bin/google-chrome' });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
const errors = [];
page.on('pageerror', (error) => errors.push(error.message));
page.on('console', (message) => message.type() === 'error' && errors.push(message.text()));
const shot = (name) => shots && page.screenshot({ path: `${shots}/${name}.png` });
const text = (selector) => page.locator(selector).innerText();
const row = (n) => page.locator('#rows > li').nth(n);

/** The save button first says what stays readable. */
async function saveAfterReading() {
  await page.click('#save');
  assert.match(await text('#readable'), /^空白（/);
  assert.match(await text('#hidden'), /1 回/);
  await shot('6-save');
  await page.click('text=保存する');
}

try {
  await page.goto(`${base}/explain/`);
  await row(0).waitFor();
  assert.match(await row(0).innerText(), /あと 38 ミリ秒/);
  await shot('1-why');

  // Another limit for the same typing: the missed arrow now arrives.
  const config = await page.inputValue('#config');
  assert.match(await row(0).innerText(), /境目まで 38 ms/);
  await page.fill('.limit input', '120');
  await page.keyboard.press('Tab');
  assert.match(await page.inputValue('#config'), /hold_layer = "nav", after = 120 }/);
  assert.match(await text('#summary'), /2 回の結果が変わります/);
  assert.match(await row(1).innerText(), /書き替えると\s*←\s*規則どおり/);
  await shot('2-what-if');

  await page.fill('#config', config.replace('"Escape"', '"Escpae"'));
  assert.match(await text('#problems'), /7行目.*Escape/);
  await shot('3-mistake');
  await page.click('#reset');

  // Typing here: recorded only after the button, gone after "forget".
  await page.keyboard.press('a');
  await page.click('#record');
  await page.keyboard.down('Space');
  await page.waitForTimeout(320);
  assert.match(await row(0).innerText(), /押したまま[\s\S]*200 ミリ秒の時点で、まだ押されていました/);
  await page.keyboard.press('h');
  await page.keyboard.up('Space');
  assert.match(await row(1).innerText(), /H\s*→\s*←/);
  await page.mouse.click(700, 890);
  assert.match(await text('#privacy'), /止まっています/);

  const [download] = await Promise.all([page.waitForEvent('download'), saveAfterReading()]);
  const { readFileSync } = await import('node:fs');
  const saved = readFileSync(await download.path(), 'utf8');
  assert.match(saved, /"masked":true/);
  await page.click('#forget');
  assert.equal(await page.locator('#rows > li').count(), 0);
  await page.setInputFiles('#file', { name: 'r.jsonl', mimeType: 'text/plain', buffer: Buffer.from(saved) });
  await page.waitForFunction(() => document.querySelectorAll('#rows > li').length === 2);

  await page.emulateMedia({ colorScheme: 'dark' });
  await page.selectOption('#sample', '1');
  await shot('4-dark');
  await page.setViewportSize({ width: 1280, height: 800 });
  await shot('5-small');

  // Opened from a page of the app, it shows what was done there.
  const app = await browser.newPage();
  await app.goto(`${base}/explain/`);
  await app.evaluate(() => {
    window.keyrxSession = () => ({
      config: 'version = 1\n[[keyboard]]\nmatch = "*"\n[keyboard.keys]\nA = "B"\n',
      recording: '{"keyrx_recording":3,"masked":false,"keyboards":[["x"]]}\n[0,0,"A",1]\n[90000,0,"A",0]\n',
    });
  });
  const [detail] = await Promise.all([app.waitForEvent('popup'), app.evaluate(() => { window.open('/explain/'); })]);
  await detail.locator('#rows > li').first().waitFor();
  assert.match(await detail.locator('#rows > li').first().innerText(), /A\s*→\s*B/);
  assert.equal(await detail.locator('#rows > li').count(), 1);
  // The popup can close before Chrome acknowledges the click.
  const closed = detail.waitForEvent('close');
  await detail.click('#back').catch(error => {
    if (!detail.isClosed() || !error.message.includes('Target page, context or browser has been closed')) throw error;
  });
  await closed;
  assert.equal(app.isClosed(), false);
  assert.deepEqual(errors, []);
  console.log('explain: ok');
} finally {
  await browser.close();
}
