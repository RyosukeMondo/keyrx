// The settings page of the sign "K" is one page for three systems. What differs
// between them is in src/view/system.ts, and only there.
import { readdirSync, readFileSync } from 'node:fs';
import { afterEach, expect, it, vi } from 'vitest';

const AGENTS = {
  windows: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/149.0',
  mac: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Chrome/149.0',
  linux: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/149.0',
};
async function on(name: keyof typeof AGENTS) {
  vi.resetModules();
  vi.stubGlobal('navigator', { userAgent: AGENTS[name] });
  return { ...await import('../../src/view/system.ts'), ...await import('../../src/view/model.ts') };
}
afterEach(() => { vi.unstubAllGlobals(); });

it('calls the key of the system by its name there', async () => {
  const said = { windows: ['Win', '左Win', 'Win + A'], mac: ['⌘', '左command', 'command + A'], linux: ['Super', '左Super', 'Super + A'] };
  for (const name of ['windows', 'mac', 'linux'] as const) {
    const { modifierLabel, words } = await on(name);
    expect([modifierLabel('Meta'), words.key('LMeta'), words.chord(['LMeta', 'A'])]).toEqual(said[name]);
  }
});

it('leads back to the page where the system shows keyrx', async () => {
  const { system: windows } = await on('windows');
  const { system: linux } = await on('linux');
  expect(windows.start).toContain('スタートメニュー');
  expect((await on('mac')).system.start).toContain('メニューバー');
  for (const text of [linux.start, linux.lost, linux.expired, linux.refused, linux.unprepared]) {
    expect(text).toContain('アプリの一覧');
  }
  expect(JSON.stringify(linux)).not.toMatch(/トレイ|スタートメニュー|メニューバー/);
});

it('has no words of one system in the page itself', () => {
  const folder = new URL('../../src/view/', import.meta.url);
  for (const file of readdirSync(folder).filter((f) => /\.tsx?$/.test(f) && f !== 'system.ts')) {
    const said = readFileSync(new URL(file, folder), 'utf8').match(/['"`>][^'"`<]*(トレイ|メニューバー|スタートメニュー|Windows の)[^'"`<]*/);
    expect(said?.[0], file).toBeUndefined();
  }
});
