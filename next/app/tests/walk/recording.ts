// A recording starts after Enter and Space are held on the keyboard for a second.
import type { Page } from '@playwright/test';

export async function startRecording(page: Page) {
  await page.click('#record-start');
  await page.waitForSelector('#hold-keys');
  await page.keyboard.down('Enter');
  await page.keyboard.down('Space');
  await page.waitForSelector('#stop');
  await page.keyboard.up('Space');
  await page.keyboard.up('Enter');
}
