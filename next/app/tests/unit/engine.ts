// The engine for tests in Node: the same WebAssembly file the page loads.
import { readFileSync } from 'node:fs';
import { initSync } from '../../src/engine/keyrx_web.js';

export function engineFromDisk(): void {
  initSync({ module: readFileSync(new URL('../../src/engine/keyrx_web_bg.wasm', import.meta.url)) });
}
