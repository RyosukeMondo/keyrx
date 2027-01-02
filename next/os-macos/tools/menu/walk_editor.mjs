// Browser clock only. No service, real profile, prompts or writes.
import { createRequire } from 'node:module';
const app = new URL('../../../app/', import.meta.url);
const { chromium, expect } = createRequire(new URL('package.json', app))('@playwright/test');
import { fileURLToPath } from 'node:url';
const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  await page.clock.install();
  const text = 'version = 1\n[[keyboard]]\n[keyboard.keys]\nW = "A"\n';
  const before = { tap: 'A', hold: 'none' };
  const after = { tap: 'O', hold: 'none' };
  const host = 'http://127.0.0.1:43871';
  const calls = [];
  let pings = 0;
  const files = { '/': 'index.html', '/view.js': 'edit.js', '/view.css': 'edit.css' };
  await page.route(host + '/**', async route => {
    const request = route.request();
    const path = new URL(request.url()).pathname;
    if (Object.hasOwn(files, path)) {
      const asset = new URL('dist-viewer/' + files[path], app);
      return route.fulfill({ path: fileURLToPath(asset) });
    }
    if (path === '/ping') {
      expect(request.method()).toBe('POST');
      expect(request.headers()['x-keyrx-edit']).toBeUndefined();
      pings++;
      return route.fulfill({ json: { ok: true } });
    }
    calls.push(path);
    if (path === '/current') return route.fulfill({ json: text.replace('"A"', '"O"') });
    if (path === '/state') return route.fulfill({ json: {
      file: 'test.toml', text, revision: 'test', restore: false, keys: ['A', 'O'], editable: { base: { W: before } },
    } });
    if (path === '/save') {
      expect(request.headers()['x-keyrx-edit']).toBe('test');
      const undo = calls.filter(call => call === '/save').length === 2;
      return route.fulfill({ json: {
        file: 'test.toml', text: undo ? text : text.replace('"A"', '"O"'), revision: 'saved', applied: true,
        restore: !undo, keys: ['A', 'O'], editable: { base: { W: undo ? before : after } },
      } });
    }
    if (path === '/draft') return route.fulfill({ json: {
      ticket: 'test', before: text, after: text.replace('"A"', '"O"'), rules: 1, layers: 1,
      diffs: [{ layer: 'base', key: 'W', before, after }],
    } });
    return route.abort();
  });
  const click = name => page.getByRole('button', { name, exact: true }).click();
  await page.goto(host + '/#' + 'a'.repeat(64));
  await page.locator('#snapshot [data-key="W"]').click();
  expect(pings).toBe(0);
  await click('編集');
  await page.locator('.assignment select').first().selectOption('O');
  await click('変更案に追加');
  await expect.poll(() => pings).toBe(1);
  for (let minute = 1; minute <= 4; minute++) {
    await page.clock.fastForward(60_000);
    await expect.poll(() => pings).toBe(minute + 1);
    if (minute === 2) {
      await click('差分を確認して保存へ');
      await expect(page.getByRole('dialog')).toBeVisible();
    }
  }
  await click('戻る');
  await click('使用中の配列');
  await expect(page.locator('#snapshot [data-key="W"] .legend')).toHaveText('O');
  await expect(page.getByText('未保存の変更案 1 件')).toBeVisible();
  await expect(page.getByRole('button', { name: '編集', exact: true })).toHaveCount(0);
  await click('使用中の配列を更新');
  await expect(page.locator('#snapshot [data-key="W"] .legend')).toHaveText('O');
  await click('保存した配列');
  await expect(page.locator('#snapshot [data-key="W"] .legend')).toHaveText('A');
  await click('差分を確認して保存へ');
  await click('バックアップして保存');
  await expect(page.getByRole('status')).toContainText('保存して反映しました');
  await expect(page.locator('#snapshot [data-key="W"] .legend')).toHaveText('O');
  await click('ひとつ前に戻す');
  await expect(page.getByRole('status')).toContainText('復元して反映しました');
  await expect(page.locator('#snapshot [data-key="W"] .legend')).toHaveText('A');
  await page.clock.fastForward(120_000);
  expect(pings).toBe(5);
  expect(calls).toEqual(['/state', '/draft', '/current', '/current', '/draft', '/save', '/draft', '/save']);
} finally {
  await browser.close();
}
