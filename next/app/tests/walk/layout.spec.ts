import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { expect, test } from './page.ts';

test('the running picture is independent of the draft and selection', async ({ user: { page } }) => {
  await page.keyboard.press('CapsLock');
  await page.keyboard.press('Escape');
  const draft = page.locator('#board [data-key="CapsLock"]');
  await expect(draft).toContainText('Esc');
  await page.click('#inspect');
  await expect(page.locator('#snapshot [data-key="CapsLock"] .legend')).toHaveText('Caps');
  await page.click('#snapshot [data-key="W"]');
  await expect(page.locator('dialog h3')).toContainText('W');
  await page.keyboard.press('Escape');
  await expect(page.locator('#inspect')).toBeFocused();
  await expect(draft).toHaveAttribute('aria-pressed', 'true');
  await expect(draft).toContainText('Esc');
  await page.click('#pause');
  await expect(page.locator('#inspect')).toHaveCount(0);
  // If the service disappeared between showing the button and opening its dialog.
  await page.evaluate(() => window.keyrxDemo?.store.dialog('inspect'));
  await expect(page.locator('dialog')).toContainText('実効配列を取得できません');
  await expect(page.locator('#snapshot')).toHaveCount(0);
});

test('the same JIS rules on PC and Mac, including the keys outside the picture', async ({ page }) => {
  const text = readFileSync(new URL('../../../../examples/dvorak_jis_layers.toml', import.meta.url), 'utf8');
  await page.addInitScript((toml) => {
    const files = [['sample', { file: 'sample.toml', form: 'toml', text: toml }]];
    sessionStorage.setItem('keyrx-demo', JSON.stringify({ files, active: 'sample', rules: null, paused: false }));
  }, text);
  await page.goto('/');
  await page.waitForSelector('body[data-ready="yes"]');
  for (const layout of ['jis', 'mac'] as const) {
    await page.evaluate((layout) => window.keyrxDemo?.store.prefs({ layout }), layout);
    await page.click('#inspect');
    const dialog = page.locator('dialog');
    const legend = (key: string) => dialog.locator(`[data-key="${key}"] .legend`);
    await expect(dialog.locator('.tag')).toContainText('579');
    await expect(legend('W')).toHaveText('A');
    await expect(legend('E')).toHaveText('O');
    await expect(dialog.locator('tbody')).toContainText('PrintScreen');
    const select = dialog.locator('select');
    await select.selectOption({ label: layout === 'mac' ? '左command を押している間' : '左Win を押している間' });
    await expect(legend('W')).toHaveText('0');
    await expect(legend('E')).toHaveText('9');
    await expect(dialog.locator('tbody tr')).toHaveCount(36);
    await legend('W').click();
    await expect(dialog.locator('tbody')).toContainText('W を押すと A になる');
    await expect(dialog.locator('tbody')).toContainText('W を押すと 0 になる');
    await page.keyboard.press('Escape');
  }
});

test('the single file opens offline, changes keyboards and clears an invalid replacement', async ({ page }, info) => {
  const input = `version = 1
# </script><script>document.title = 'untrusted'</script>
[[keyboard]]
match = "Desk"
[keyboard.keys]
W = "A"
[[keyboard]]
match = "*"
[keyboard.keys]
W = "O"
`;
  const builder = fileURLToPath(new URL('../../build-viewer.js', import.meta.url));
  execFileSync(process.execPath, [builder, '--stdin'], { input, cwd: info.outputPath() });
  const requests: string[] = [];
  page.on('request', (request) => { if (!/^(file|data):/.test(request.url())) requests.push(request.url()); });
  await page.context().setOffline(true);
  await page.goto(pathToFileURL(info.outputPath('dist-viewer', 'KeyRx.html')).href);
  const key = page.locator('#snapshot [data-key="W"] .legend');
  await expect(key).toHaveText('A');
  await expect(page).toHaveTitle('KeyRx');
  await page.locator('.layout-view select').first().selectOption('*');
  await expect(key).toHaveText('O');
  const file = page.locator('input[type="file"]');
  await file.setInputFiles({ name: 'bad.toml', mimeType: 'text/plain', buffer: Buffer.from('bad file') });
  await expect(page.getByRole('alert')).toBeVisible();
  await expect(key).toHaveCount(0);
  await file.setInputFiles({ name: 'again.toml', mimeType: 'text/plain', buffer: Buffer.from(input) });
  await expect(key).toHaveText('A');
  expect(requests).toEqual([]);
});

test('the local page refreshes from the service and clears stale keys on failure', async ({ page }, info) => {
  const builder = fileURLToPath(new URL('../../build-viewer.js', import.meta.url));
  execFileSync(process.execPath, [builder], { cwd: info.outputPath() });
  const host = 'http://127.0.0.1:43871';
  const key = 'a'.repeat(64);
  let next: string | null = 'A';
  await page.route(host + '/**', async (route) => {
    const request = route.request();
    const path = new URL(request.url()).pathname;
    if (path === '/state') {
      expect(request.method()).toBe('POST');
      expect(request.headers()['x-keyrx']).toBe(key);
      const text = next && `version = 1\n[[keyboard]]\n[keyboard.keys]\nW = "${next}"\n`;
      await route.fulfill({ contentType: 'application/json', body: JSON.stringify(text) });
    } else if (['/', '/view.js', '/view.css'].includes(path)) {
      await route.fulfill({ path: info.outputPath('dist-viewer', path === '/' ? 'index.html' : path.slice(1)) });
    } else await route.abort();
  });
  await page.goto(host + '/#' + key);
  const cap = page.locator('#snapshot [data-key="W"] .legend');
  const refresh = page.getByRole('button', { name: '実効配列を更新' });
  await expect(cap).toHaveText('A');
  await expect(page.getByText(/3分以上/)).toBeVisible();
  next = 'B';
  await refresh.click();
  await expect(cap).toHaveText('B');
  next = null;
  await refresh.click();
  await expect(page.getByRole('alert')).toContainText('開き直してください');
  await expect(cap).toHaveCount(0);
});
