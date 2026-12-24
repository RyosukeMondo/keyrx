// The engines for tests in Node: the same WebAssembly files the page loads.
import { readFileSync } from 'node:fs';
import { initSync } from '../../src/engine/keyrx_web.js';
import { initSync as initScripts, run_script } from '../../src/engine-scripts/keyrx_web.js';
import { readAnswer, type RunScript } from '../../src/backend/scripts.ts';

const read = (folder: string) => readFileSync(new URL(`../../src/${folder}/keyrx_web_bg.wasm`, import.meta.url));

export function engineFromDisk(): void {
  initSync({ module: read('engine') });
}

/** What the worker does, without a worker. */
export const runScript: RunScript = (file, text, others) =>
  Promise.resolve().then(() => {
    initScripts({ module: read('engine-scripts') });
    try {
      return readAnswer({ good: run_script(file, text, JSON.stringify(others)) });
    } catch (error) {
      if (typeof error !== 'string') throw error;
      return readAnswer({ bad: error });
    }
  });
