// The page with the pretended service, from the disk: no other port.
import { readFileSync } from 'node:fs';
import type { Page } from '@playwright/test';
import { FOLDER } from './build.ts';

const TYPES: Record<string, string> = { html: 'text/html', js: 'text/javascript', css: 'text/css', wasm: 'application/wasm' };

export const serve = (page: Page) => page.route('**/service/**', (route) => {
  const path = new URL(route.request().url()).pathname.replace('/service/', '') || 'index.html';
  return route.fulfill({ body: readFileSync(`${FOLDER}${path}`), contentType: TYPES[path.split('.').at(-1) ?? ''] ?? 'application/octet-stream' });
});

export async function openService(page: Page): Promise<void> {
  await serve(page);
  await page.goto('./service/');
  await page.waitForSelector('body[data-ready="yes"]');
}
