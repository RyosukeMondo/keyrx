// Fake computer and private profiles. Only the device list and synthetic row
// responses are simulated in Chromium. The tray owns file I/O and validation.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createRequire } from 'node:module';
import { once } from 'node:events';
import { join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { readFile, writeFile, mkdtemp, mkdir } from 'node:fs/promises';
const { chromium, expect } = createRequire(new URL('../../app/package.json', import.meta.url))('@playwright/test');
const root = await mkdtemp(join(tmpdir(), 'keyrx-redisplay-'));
const folder = join(root, 'profiles');
const file = join(folder, 'daily.toml');
const geometry = join(folder, '.keyrx-layout.json');
const original = await readFile('examples/dvorak_jis_layers.toml', 'utf8');
const out = resolve('target/redisplay-shots');
await mkdir(out, { recursive: true });
await mkdir(folder);
await writeFile(file, original);
const exe = resolve(process.env.CARGO_TARGET_DIR ?? 'target', 'debug/examples/viewer');
const browser = await chromium.launch();
const page = await browser.newPage({viewport:{width:1280,height:800}, locale:'ja-JP'});
const shot = name => page.screenshot({path:join(out,name+'.png'), animations:'disabled', fullPage:true});
const click = name => page.getByRole('button',{name,exact:true}).click();
const shape = () => page.locator('.toolbar .line > button').first().click();
const device = page.getByLabel('対象の機器');
const keys = page.locator('#board .cap');
const notice = page.locator('.layout-status');
const rowButton = page.getByRole('button',{name:'⌨ 順に押して登録'});
const a = {id:'sample',label:'仮想 JIS',handle:'test'};
const b = {id:'7123456789abcdef',label:'別の機器',handle:'second'};
let devices = [a,b], row, registered = 0;
await page.route('**/layouts',async route => {
  const response = await route.fetch();
  const data = await response.json();
  assert.deepEqual(data.devices,[a]);
  await route.fulfill({response,json:{...data,devices,confirmed:data.confirmed && devices.some(d => d.handle===a.handle)}});
});
await page.route('**/register',async route => {
  assert.deepEqual(JSON.parse(route.request().headers()['x-keyrx-edit']),a);
  assert(row);
  registered++;
  await route.fulfill({json:{ok:true}});
});
await page.route('**/row',async route => route.fulfill({json:{row}}));
const host = spawn(exe,[root],{stdio:['ignore','pipe','inherit']});
async function reload() {
  const read = page.waitForResponse(r => r.url().endsWith('/layouts'));
  await click('読み込み直す');
  await read;
  await expect(keys).toHaveCount(86);
}
try {
  const [url] = await once(host.stdout,'data');
  await page.goto(String(url).trim()).catch(()=>{throw Error('navigation')});
  await shape();
  await device.selectOption('0');
  await click('コンパクト JIS');
  await click('物理配列を保存');
  await expect(keys).toHaveCount(86);
  const saved = await readFile(geometry,'utf8');
  devices = [b,a];
  await reload();
  await shot('01-unique');
  assert.equal(JSON.parse(saved).id,a.id);
  assert.deepEqual(Object.keys(JSON.parse(saved)).sort(),['id','kind','rows']);
  await expect(notice).toContainText('と一致');
  await page.locator('#key-B').click();
  await page.locator('[data-layer="mod2"]').click();
  await expect(page.locator('.chosen')).toContainText('502 行目');
  await click('✎ 編集');
  await page.getByRole('dialog').getByRole('button',{name:'Tab',exact:true}).click();
  await click('差分を確認');
  await expect(page.locator('dialog pre')).toContainText('LShift+Tab');
  assert.equal(await readFile(file,'utf8'),original);
  await click('バックアップして保存');
  await expect(page.locator('.files')).toContainText('反映済み');
  const changed = original.split('\n');
  changed[501] = changed[501].replace('LShift+Equal','LShift+Tab');
  assert.equal(await readFile(file,'utf8'),changed.join('\n'));
  assert.equal(await readFile(join(folder,'daily.keyrx-backup'),'utf8'),original);
  await expect(page.locator('.chosen h2')).toContainText('Enter');
  await page.locator('[data-layer="mod2"]').click();
  await expect(page.locator('.chosen h2')).toContainText('Shift + Tab');
  await shot('02-edited');
  await click('↶ 復元');
  await click('差分を確認');
  await click('復元する');
  await expect(page.locator('.files')).toContainText('反映済み');
  await expect(page.locator('.source')).toContainText('復元して反映しました');
  await page.locator('[data-layer="mod2"]').click();
  await expect(page.locator('.chosen h2')).toContainText('Shift + ^');
  assert.equal(await readFile(file,'utf8'),original);
  assert.equal(await readFile(geometry,'utf8'),saved);
  console.log('PASS unique target after reorder, 86 positions persist through edit M+B, reload and exact restore');

  for (const [list,reason,name] of [
    [[a,{...b,label:a.label}],'同型','03-same-model'],
    [[{...b,id:a.id},a],'重複','04-duplicate-id'],
    [[b],'見つかりません','05-other-only'],
    [[], '見つかりません','06-absent'],
    [[{...a,handle:'new'}], '再接続','07-reconnected'],
  ]) {
    devices = list;
    await reload();
    await expect(notice).toContainText(reason);
    await shot(name);
    await shape();
    await expect(device).toHaveValue('-2');
    await expect(rowButton).toBeDisabled();
    await expect(page.getByRole('button',{name:'物理配列を保存'})).toBeDisabled();
    await click('保存済み');
    await expect(device).toHaveValue('-2');
    await expect(rowButton).toBeDisabled();
    if (name === '07-reconnected') {
      await device.selectOption('0');
      await click('物理配列を保存');
      await expect(page.locator('dialog')).toContainText('接続が変わりました');
    }
    await click('閉じる');
    assert.equal(await readFile(geometry,'utf8'),saved);
  }
  assert.equal(registered,0);
  console.log('PASS duplicate, missing, replacement and reconnect are preview only, stale binding refused');

  devices = [b,a];
  await shape();
  await device.selectOption('1');
  await click('＋ 左上から作る');
  const fixture = await readFile('next/os-windows/tests/compact_jis.txt','utf8');
  const rows = fixture.trim().split(/\r?\n/).map(s=>s.split(' '));
  assert.deepEqual(JSON.parse(saved).rows.map(line=>line.map(position=>position[0])),rows);
  let count=0;
  const feed = async events => {
    row = events;
    await rowButton.click();
    count += events.length;
    await expect(page.locator('.preview .cap')).toHaveCount(count);
  };
  for (const keys of rows.slice(0,5)) {
    await feed(keys);
    await click('↵ 行末');
  }
  await feed(['LCtrl']);
  await page.getByLabel('手動キー').selectOption('Fn');
  await click('＋ 手動追加');
  count++;
  await feed(rows[5].slice(2));
  assert.equal(registered,7);
  await click('物理配列を保存');
  await expect(page.locator('dialog')).toHaveCount(0);
  await reload();
  await expect(page.locator('.toolbar')).toContainText('手作り配列');
  assert.deepEqual(JSON.parse(await readFile(geometry,'utf8')).rows.map(line=>line.map(position=>position[0])),rows);
  await shot('08-synthetic');
  console.log('PASS 85 synthetic positions from 7 row responses plus manual Fn, 6 rows 86 positions after reload');
  await writeFile(geometry,'{bad');
  const read = page.waitForResponse(r => r.url().endsWith('/layouts'));
  await click('読み込み直す');
  await read;
  await expect(notice).toContainText('読めません');
  await shape();
  await expect(page.getByRole('button',{name:'物理配列を保存'})).toBeDisabled();
  await shot('09-corrupt');
  await click('閉じる');
  assert.equal(await readFile(geometry,'utf8'),'{bad');
  assert.equal(await readFile(file,'utf8'),original);
  console.log('PASS damaged file preserved and settings unchanged');
} catch(error) { await shot("failure"); throw error;
} finally {
  if (host.exitCode === null) host.kill();
  await browser.close();
}
