// Scripts in the demo page. The larger engine that runs them is loaded when the
// first script is opened, into a worker of its own: a script can end the engine
// that runs it, and must not end the page's.
import { BackendError, type ScriptResult } from './types.ts';

export type RunScript = (file: string, text: string, others: Record<string, string>) => Promise<ScriptResult>;

/** What the worker answers: the result or a list of problems, both as JSON. */
export type WorkerAnswer = { good: string } | { bad: string };

const PATIENCE_MS = 15_000;

interface Told {
  file: string;
  line: number;
  message: string;
}

const placed = ({ file, line, message }: Told) => ({ place: { file, line }, message });

export function readAnswer(answer: WorkerAnswer): ScriptResult {
  if ('bad' in answer) throw new BackendError('the script has mistakes', (JSON.parse(answer.bad) as Told[]).map(placed));
  const told = JSON.parse(answer.good) as Omit<ScriptResult, 'notes'> & { notes: Told[] };
  return { ...told, notes: told.notes.map(placed) };
}

export const runInWorker: RunScript = (file, text, others) =>
  new Promise((resolve, reject) => {
    const worker = new Worker(new URL('./script-worker.ts', import.meta.url), { type: 'module' });
    const failed = (message: string) => finish(() => reject(new BackendError(message, [{ place: { file, line: 0 }, message }])));
    const timer = setTimeout(() => failed('the script took too long and was stopped'), PATIENCE_MS);
    function finish(tell: () => void) {
      clearTimeout(timer);
      worker.terminate();
      tell();
    }
    worker.onerror = () => failed('the script could not be run');
    worker.onmessage = (event: MessageEvent<WorkerAnswer>) => finish(() => resolve(Promise.resolve(event.data).then(readAnswer)));
    worker.postMessage([file, text, JSON.stringify(others)]);
  });
