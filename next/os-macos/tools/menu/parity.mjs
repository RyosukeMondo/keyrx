// Three native adapters, one service and one example. No desktop session,
// installed keyboard, private launch address or personal profile in the shots.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { copyFile, mkdir, mkdtemp, readFile, realpath, rm, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const { chromium, expect } = createRequire(new URL('../../../app/package.json', import.meta.url))('@playwright/test');
const root = await realpath(await mkdtemp(join(tmpdir(), 'kr-')));
const home = join(root, 'fixture');
const out = resolve('target/parity');
const file = join(home, '.config/keyrx-next/profiles/dvorak_jis_layers.toml');
const original = await readFile('examples/dvorak_jis_layers.toml', 'utf8');
const browser = await chromium.launch({ executablePath: process.env.KEYRX_TEST_CHROME });
const hosts = [];
async function open(binary, args, env) {
  const host = spawn(binary, args, { env, stdio: ['ignore', 'pipe', 'inherit'] });
  hosts.push(host);
  const url = await Promise.race([
    once(host.stdout, 'data').then(([data]) => String(data).trim()),
    once(host, 'exit').then(() => { throw Error('The helper exited early'); }),
  ]);
  const page = await browser.newPage({ viewport: { width: 1440, height: 1024 }, locale: 'ja-JP', timezoneId: 'Asia/Tokyo' });
  page.setDefaultTimeout(8000);
  await page.goto(url).catch(() => { throw Error('Could not open settings'); });
  await expect(page.locator('#key-W .legend')).toHaveText('A');
  await page.evaluate(() => document.fonts.ready);
  assert.equal(await page.evaluate(() => location.hash), '');
  return page;
}
const click = (page, name) => page.getByRole('button', { name, exact: true }).click();
try {
  await mkdir(out, { recursive: true });
  await mkdir(join(home, '.config/keyrx-next/profiles'), { recursive: true, mode: 0o700 });
  await writeFile(file, original, { mode: 0o600 });
  const helper = join(root, 'keyrx-view');
  await copyFile('next/app/view-server/target/debug/keyrx-view', helper);
  const windows = await open(resolve('target/debug/examples/viewer'), [home, '--parity'], process.env);
  const mac = await open(helper, [helper, '--edit'], { ...process.env, HOME: home });
  const linux = await open(resolve('target/debug/examples/page'), [], {
    ...process.env, HOME: home, XDG_CONFIG_HOME: join(home, '.config'),
    KEYRX_SOCKET: join(home, '.local/state/keyrx-next/control.sock'),
  });
  const pages = [['windows', windows], ['mac', mac], ['linux', linux]];
  // Use the same font, platform labels and input on each side. All pages
  // use the actual platform entry point, including their bundled WASM.
  for (const screen of ['keyboard', 'assignment', 'review']) {
    const shots = [];
    for (const [name, page] of pages) {
      if (screen === 'assignment') {
        await page.locator('#key-D').click();
        await click(page, '⇄ 交換');
        await page.getByLabel('入れ替えるキー').selectOption('G');
      } else if (screen === 'review') {
        await click(page, '差分を確認');
        await expect(page.locator('dialog pre')).toBeVisible();
      }
      await page.mouse.move(0, 0);
      shots.push(await page.screenshot({ path: join(out, screen + '-' + name + '.png'), animations: 'disabled', mask: [page.locator('.path')] }));
    }
    const row = await browser.newPage({ viewport: { width: 1440 * pages.length, height: 1024 } });
    await row.setContent('<style>body{display:flex;margin:0}</style>' + shots.map(s => '<img src="data:image/png;base64,' + s.toString('base64') + '">').join(''));
    await row.screenshot({ path: join(out, screen + '.png') });
    // Chromium may round antialiasing at a curved edge by one level, and under
    // load draws the joint of two painted tiles (a few pixels) another way from
    // one shot to the next. One other letter is more than 20 pixels.
    // Compare the decoded channels, never PNG metadata or compression.
    const differences = await row.evaluate(() => {
      const canvas = document.createElement('canvas');
      canvas.width = 1440;
      canvas.height = 1024;
      const context = canvas.getContext('2d');
      const [first, ...others] = [...document.images].map(image => {
        context.drawImage(image, 0, 0);
        return context.getImageData(0, 0, canvas.width, canvas.height).data;
      });
      return others.map(other => {
        let pixels = 0;
        for (let i = 0; i < first.length; i += 4) {
          if ([0, 1, 2].some(c => Math.abs(first[i + c] - other[i + c]) > 2)) pixels++;
        }
        return pixels;
      });
    });
    await row.close();
    differences.forEach((difference, i) => {
      assert(difference <= 8, `${screen}: ${pages[i + 1][0]} differs from windows in ${difference} pixels`);
    });
  }
  assert.equal(await readFile(file, 'utf8'), original);
  await click(windows, '閉じる');
  await click(linux, '閉じる');
  await click(mac, 'バックアップして保存');
  await expect(mac.locator('.source')).toContainText('保存して反映しました');
  await expect(mac.locator('#key-D .legend')).toHaveText('K');
  for (const page of [windows, linux]) await expect(page.locator('#key-D .legend')).toHaveText('K');
  await click(mac, 'ひとつ前に戻す');
  await expect(mac.locator('.source')).toContainText('復元して反映しました');
  for (const page of [windows, linux]) await expect(page.locator('#key-D .legend')).toHaveText('Q');
  assert.equal(await readFile(file, 'utf8'), original);
  // The page of Linux saves and takes back by itself, too.
  await linux.locator('#key-D').click();
  await click(linux, '⇄ 交換');
  await linux.getByLabel('入れ替えるキー').selectOption('G');
  await click(linux, '差分を確認');
  await expect(linux.locator('dialog pre')).toBeVisible();
  await click(linux, 'バックアップして保存');
  await expect(linux.locator('.source')).toContainText('保存して反映しました');
  await expect(mac.locator('#key-D .legend')).toHaveText('K');
  await click(linux, 'ひとつ前に戻す');
  await expect(linux.locator('.source')).toContainText('復元して反映しました');
  await expect(mac.locator('#key-D .legend')).toHaveText('Q');
  assert.equal(await readFile(file, 'utf8'), original);
  await mac.locator('#key-B').click();
  await click(mac, '✎ 編集');
  await mac.getByLabel('出力 1', { exact: true }).selectOption('Tab');
  await click(mac, '差分を確認');
  await expect(mac.locator('dialog')).toContainText('保護キー');
  assert.equal(await readFile(file, 'utf8'), original);
  await click(mac, '閉じる');
  async function swap() {
    await mac.locator('#key-D').click();
    await click(mac, '⇄ 交換');
    await mac.getByLabel('入れ替えるキー').selectOption('G');
    await click(mac, '差分を確認');
    await expect(mac.locator('dialog pre')).toBeVisible();
  }
  // Native reviews and concurrent file edits must invalidate a web receipt.
  await swap();
  const pending = join(home, '.local/state/keyrx-layout/pending.json');
  await writeFile(pending, '{}');
  await click(mac, 'バックアップして保存');
  await expect(mac.locator('dialog')).toContainText('確認待ち');
  assert.equal(await readFile(file, 'utf8'), original);
  await rm(pending);
  await click(mac, '閉じる');
  await swap();
  const external = original + '\\n# another editor\\n';
  await writeFile(file, external);
  await click(mac, 'バックアップして保存');
  await expect(mac.locator('dialog')).toContainText('編集中に設定が変わりました');
  assert.equal(await readFile(file, 'utf8'), external);
  console.log('PASS identical keyboard, assignment and review, shared live save, undo and protected input');
} finally {
  await browser.close();
  for (const host of hosts) if (host.exitCode === null) host.kill();
  await rm(root, { recursive: true, force: true });
}
