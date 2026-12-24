// Puts pictures side by side: `node tests/walk/sheet.ts out.png a.png b.png`
import { chromium } from '@playwright/test';
import { readFileSync } from 'node:fs';

const [out = 'sheet.png', ...files] = process.argv.slice(2);
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1900, height: 100 } });
const images = files.map((f) => `<figure><img src="data:image/png;base64,${readFileSync(f).toString('base64')}"><figcaption>${f}</figcaption></figure>`);
await page.setContent(`<style>body{margin:0;display:grid;grid-template-columns:1fr 1fr;gap:8px;background:#c0f}figure{margin:0}img{max-width:100%;display:block}figcaption{font:12px monospace;background:#fff}</style>${images.join('')}`);
await page.screenshot({ path: out, fullPage: true });
await browser.close();
