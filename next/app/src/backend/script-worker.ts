// Runs one script and is thrown away; see `scripts.ts`.
import init, { run_script } from '../engine-scripts/keyrx_web.js';
import type { WorkerAnswer } from './scripts.ts';

const answer = (say: WorkerAnswer) => postMessage(say);

onmessage = async (event: MessageEvent<[string, string, string]>) => {
  await init();
  try {
    answer({ good: run_script(...event.data) });
  } catch (error) {
    // The engine itself ended: only `onerror` can tell that.
    if (typeof error !== 'string') throw error;
    answer({ bad: error });
  }
};
